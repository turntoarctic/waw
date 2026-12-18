use std::path::Path;

/// 一次复制捕获的内容（来自轮询线程，去重键 = hash）
pub struct NewClip {
    pub ts: i64,
    pub hash: u64,
    pub text: Option<String>,
    pub html: Option<String>,
    pub image_png: Option<Vec<u8>>,
    pub source_app: Option<String>,
}

/// 一条历史记录
#[derive(Debug, Clone)]
pub struct ClipItem {
    pub id: i64,
    pub ts: i64,
    pub hash: u64,
    pub text: Option<String>,
    pub html: Option<String>,
    pub image_png: Option<Vec<u8>>,
    pub pinned: bool,
    pub source_app: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipCategory {
    pub id: i64,
    pub name: String,
    /// Palette index in `ui::theme::CATEGORY_COLORS`.
    pub color: u8,
}

pub struct Store {
    conn: rusqlite::Connection,
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = rusqlite::Connection::open(path)?;
        Self::migrate(&conn)?;
        Ok(Self { conn })
    }

    /// 建表并把 v1 数据库原地升级到带置顶字段的 v2。
    ///
    /// 旧版本没有迁移记录，所以这里以 `PRAGMA table_info` 的真实列作为依据，
    /// 而不是只相信 `user_version`；升级只加列，不动已有历史。
    fn migrate(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS items (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 ts INTEGER NOT NULL,
                 hash INTEGER NOT NULL,
                 text TEXT,
                 html TEXT,
                 image BLOB,
                 pinned INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS categories (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL UNIQUE,
                 color INTEGER NOT NULL DEFAULT 0
             );
             CREATE TABLE IF NOT EXISTS item_categories (
                 category_id INTEGER NOT NULL,
                 item_id INTEGER NOT NULL,
                 PRIMARY KEY (category_id, item_id)
             );
             CREATE TABLE IF NOT EXISTS settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );",
        )?;
        let has_pinned = {
            let mut stmt = conn.prepare("PRAGMA table_info(items)")?;
            let columns = stmt.query_map([], |r| r.get::<_, String>(1))?;
            let mut found = false;
            for column in columns {
                if column? == "pinned" {
                    found = true;
                    break;
                }
            }
            found
        };
        if !has_pinned {
            conn.execute(
                "ALTER TABLE items ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0",
                [],
            )?;
        }
        let has_source_app = {
            let mut stmt = conn.prepare("PRAGMA table_info(items)")?;
            let columns = stmt.query_map([], |r| r.get::<_, String>(1))?;
            let mut found = false;
            for column in columns {
                if column? == "source_app" {
                    found = true;
                    break;
                }
            }
            found
        };
        if !has_source_app {
            conn.execute("ALTER TABLE items ADD COLUMN source_app TEXT", [])?;
        }
        let has_color = {
            let mut stmt = conn.prepare("PRAGMA table_info(categories)")?;
            let columns = stmt.query_map([], |r| r.get::<_, String>(1))?;
            let mut found = false;
            for column in columns {
                if column? == "color" {
                    found = true;
                    break;
                }
            }
            found
        };
        if !has_color {
            conn.execute(
                "ALTER TABLE categories ADD COLUMN color INTEGER NOT NULL DEFAULT 0",
                [],
            )?;
            // 旧版本按 id 轮换四种颜色；迁移后保持原有观感。
            conn.execute("UPDATE categories SET color = id % 4", [])?;
        }
        conn.execute_batch("PRAGMA user_version = 6;")?;
        Ok(())
    }

    /// 按 hash 去重插入：已有→更新 ts 返回该条；与最新同 hash→None；否则插入返回 Some
    pub fn upsert(&self, n: &NewClip) -> rusqlite::Result<Option<ClipItem>> {
        let existing: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM items WHERE hash = ?1 ORDER BY ts DESC LIMIT 1",
                [n.hash as i64],
                |r| r.get(0),
            )
            .ok();
        if let Some(id) = existing {
            let newest: i64 =
                self.conn
                    .query_row("SELECT ts FROM items ORDER BY ts DESC LIMIT 1", [], |r| {
                        r.get(0)
                    })?;
            if newest == n.ts {
                return Ok(None);
            }
            self.conn.execute(
                "UPDATE items SET ts = ?1, source_app = COALESCE(?2, source_app) WHERE id = ?3",
                rusqlite::params![n.ts, n.source_app.as_deref(), id],
            )?;
            return Ok(Some(self.by_id(id)?));
        }
        self.conn.execute(
            "INSERT INTO items (ts, hash, text, html, image, source_app)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            rusqlite::params![
                n.ts,
                n.hash as i64,
                n.text,
                n.html,
                n.image_png,
                n.source_app.as_deref()
            ],
        )?;
        Ok(Some(self.by_id(self.conn.last_insert_rowid())?))
    }

    fn by_id(&self, id: i64) -> rusqlite::Result<ClipItem> {
        self.conn.query_row(
            "SELECT id, ts, hash, text, html, image, pinned, source_app FROM items WHERE id = ?1",
            [id],
            row_to_item,
        )
    }

    pub fn recent(&self, limit: i64) -> rusqlite::Result<Vec<ClipItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ts, hash, text, html, image, pinned, source_app FROM items ORDER BY ts DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], row_to_item)?;
        rows.collect::<Result<_, _>>()
    }

    pub fn older_than(&self, ts: i64, limit: i64) -> rusqlite::Result<Vec<ClipItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ts, hash, text, html, image, pinned, source_app FROM items WHERE ts < ?1 ORDER BY ts DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map([ts, limit], row_to_item)?;
        rows.collect::<Result<_, _>>()
    }

    /// 置顶/取消置顶。id 不存在时返回 `None`。
    pub fn set_pinned(&self, id: i64, pinned: bool) -> rusqlite::Result<Option<ClipItem>> {
        let changed = self.conn.execute(
            "UPDATE items SET pinned = ?1 WHERE id = ?2",
            rusqlite::params![pinned, id],
        )?;
        if changed == 0 {
            Ok(None)
        } else {
            Ok(Some(self.by_id(id)?))
        }
    }

    /// 删除单条历史。返回是否真的删掉了一行。
    pub fn delete(&self, id: i64) -> rusqlite::Result<bool> {
        Ok(self.conn.execute("DELETE FROM items WHERE id = ?1", [id])? > 0)
    }

    pub fn clear(&self) -> rusqlite::Result<usize> {
        self.conn.execute("DELETE FROM items", [])
    }

    pub fn categories(&self) -> rusqlite::Result<Vec<ClipCategory>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, color FROM categories ORDER BY id")?;
        let rows = stmt.query_map([], |row| {
            Ok(ClipCategory {
                id: row.get(0)?,
                name: row.get(1)?,
                color: row.get::<_, i64>(2)? as u8,
            })
        })?;
        rows.collect()
    }

    pub fn category_items(&self) -> rusqlite::Result<Vec<(i64, i64)>> {
        let mut stmt = self.conn.prepare(
            "SELECT category_id, item_id FROM item_categories ORDER BY category_id, item_id",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect()
    }

    /// 新建分类，并把当前可见的条目保存为该分类的初始成员。
    pub fn create_category(
        &self,
        name: &str,
        color: u8,
        item_ids: &[i64],
    ) -> rusqlite::Result<ClipCategory> {
        self.conn.execute(
            "INSERT INTO categories (name, color) VALUES (?1, ?2)",
            rusqlite::params![name, color as i64],
        )?;
        let id = self.conn.last_insert_rowid();
        let mut insert = self.conn.prepare(
            "INSERT OR IGNORE INTO item_categories (category_id, item_id) VALUES (?1, ?2)",
        )?;
        for &item_id in item_ids {
            insert.execute([id, item_id])?;
        }
        Ok(ClipCategory {
            id,
            name: name.to_string(),
            color,
        })
    }

    pub fn set_category_color(&self, id: i64, color: u8) -> rusqlite::Result<bool> {
        Ok(self.conn.execute(
            "UPDATE categories SET color = ?1 WHERE id = ?2",
            rusqlite::params![color as i64, id],
        )? > 0)
    }

    /// 一个条目只属于一个自定义分类：移动时先清掉旧的成员关系，再写入目标。
    /// `target = None` 表示移回默认的「剪贴板」分类。
    pub fn move_item_to_category(&self, item_id: i64, target: Option<i64>) -> rusqlite::Result<()> {
        let transaction = self.conn.unchecked_transaction()?;
        transaction.execute("DELETE FROM item_categories WHERE item_id = ?1", [item_id])?;
        if let Some(category_id) = target {
            transaction.execute(
                "INSERT OR IGNORE INTO item_categories (category_id, item_id) VALUES (?1, ?2)",
                rusqlite::params![category_id, item_id],
            )?;
        }
        transaction.commit()
    }

    pub fn setting(&self, key: &str) -> rusqlite::Result<Option<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT value FROM settings WHERE key = ?1")?;
        let mut rows = stmt.query([key])?;
        rows.next()?.map(|row| row.get(0)).transpose()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            rusqlite::params![key, value],
        )?;
        Ok(())
    }

    pub fn rename_category(&self, id: i64, name: &str) -> rusqlite::Result<bool> {
        Ok(self.conn.execute(
            "UPDATE categories SET name = ?1 WHERE id = ?2",
            rusqlite::params![name, id],
        )? > 0)
    }

    /// 删除自定义分类时连同其成员条目一起永久删除。
    ///
    /// 先删成员条目，再删成员关系和分类本身，三步在同一事务内完成；
    /// 返回被删除的条目数量，分类不存在时返回 `None`。
    pub fn delete_category(&self, id: i64) -> rusqlite::Result<Option<usize>> {
        let transaction = self.conn.unchecked_transaction()?;
        let removed_items = transaction.execute(
            "DELETE FROM items
             WHERE id IN (SELECT item_id FROM item_categories WHERE category_id = ?1)",
            [id],
        )?;
        transaction.execute("DELETE FROM item_categories WHERE category_id = ?1", [id])?;
        let removed_category = transaction.execute("DELETE FROM categories WHERE id = ?1", [id])?;
        transaction.commit()?;
        Ok((removed_category > 0).then_some(removed_items))
    }
}

fn row_to_item(r: &rusqlite::Row<'_>) -> rusqlite::Result<ClipItem> {
    Ok(ClipItem {
        id: r.get(0)?,
        ts: r.get(1)?,
        hash: r.get::<_, i64>(2)? as u64,
        text: r.get(3)?,
        html: r.get(4)?,
        image_png: r.get(5)?,
        pinned: r.get::<_, i64>(6)? != 0,
        source_app: r.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI64, Ordering};

    static TS: AtomicI64 = AtomicI64::new(1000);

    fn clip(hash: u64, text: &str) -> NewClip {
        NewClip {
            ts: TS.fetch_add(1, Ordering::SeqCst),
            hash,
            text: Some(text.into()),
            html: None,
            image_png: None,
            source_app: None,
        }
    }

    fn open() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("test.db")).unwrap();
        (dir, store)
    }

    #[test]
    fn insert_returns_some_and_recent_is_newest_first() {
        let (_d, s) = open();
        assert!(s.upsert(&clip(1, "a")).unwrap().is_some());
        assert!(s.upsert(&clip(2, "b")).unwrap().is_some());
        let items = s.recent(10).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].text.as_deref(), Some("b"));
        assert_eq!(items[1].text.as_deref(), Some("a"));
    }

    #[test]
    fn duplicate_hash_keeps_one_row_and_bumps_ts() {
        let (_d, s) = open();
        let first = s.upsert(&clip(1, "a")).unwrap().unwrap();
        let again = s.upsert(&clip(1, "a")).unwrap().unwrap();
        assert_eq!(first.id, again.id);
        assert!(again.ts > first.ts);
        assert_eq!(s.recent(10).unwrap().len(), 1);
    }

    #[test]
    fn same_hash_as_newest_is_noop() {
        let (_d, s) = open();
        let c = clip(1, "a");
        s.upsert(&c).unwrap();
        assert!(s.upsert(&c).unwrap().is_none());
    }

    #[test]
    fn older_than_pages_rest() {
        let (_d, s) = open();
        s.upsert(&clip(1, "a")).unwrap();
        s.upsert(&clip(2, "b")).unwrap();
        s.upsert(&clip(3, "c")).unwrap();
        let top = s.recent(2).unwrap();
        assert_eq!(top.len(), 2);
        let rest = s.older_than(top[1].ts, 10).unwrap();
        assert_eq!(rest.len(), 1);
        assert_eq!(rest[0].text.as_deref(), Some("a"));
    }

    #[test]
    fn clear_empties_history() {
        let (_d, s) = open();
        s.upsert(&clip(1, "a")).unwrap();
        assert_eq!(s.clear().unwrap(), 1);
        assert!(s.recent(10).unwrap().is_empty());
    }

    #[test]
    fn pin_is_persisted_and_unknown_id_is_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pins.db");
        let item_id = {
            let s = Store::open(&path).unwrap();
            let item = s.upsert(&clip(1, "pin me")).unwrap().unwrap();
            assert!(!item.pinned);
            let pinned = s.set_pinned(item.id, true).unwrap().unwrap();
            assert!(pinned.pinned);
            assert!(s.recent(10).unwrap()[0].pinned);
            assert!(s.set_pinned(99_999, true).unwrap().is_none());
            item.id
        };
        let reopened = Store::open(&path).unwrap();
        let items = reopened.recent(10).unwrap();
        assert_eq!(items.len(), 1);
        assert!(items[0].pinned);
        assert_eq!(items[0].id, item_id);
        let unpinned = reopened.set_pinned(item_id, false).unwrap().unwrap();
        assert!(!unpinned.pinned);
    }

    #[test]
    fn delete_removes_only_requested_row() {
        let (_d, s) = open();
        let a = s.upsert(&clip(1, "a")).unwrap().unwrap();
        let b = s.upsert(&clip(2, "b")).unwrap().unwrap();
        assert!(s.delete(a.id).unwrap());
        assert!(!s.delete(a.id).unwrap());
        let items = s.recent(10).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, b.id);
    }

    #[test]
    fn open_migrates_v1_table_without_losing_history() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.db");
        {
            let conn = rusqlite::Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE items (
                     id INTEGER PRIMARY KEY AUTOINCREMENT,
                     ts INTEGER NOT NULL,
                     hash INTEGER NOT NULL,
                     text TEXT,
                     html TEXT,
                     image BLOB
                 );
                 INSERT INTO items (ts, hash, text) VALUES (1234, 99, 'legacy note');",
            )
            .unwrap();
        }
        let s = Store::open(&path).unwrap();
        let items = s.recent(10).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].text.as_deref(), Some("legacy note"));
        assert!(!items[0].pinned);
        assert_eq!(items[0].source_app, None);
        let mut copied = clip(100, "from a real app");
        copied.source_app = Some("Chrome".into());
        let copied = s.upsert(&copied).unwrap().unwrap();
        assert_eq!(copied.source_app.as_deref(), Some("Chrome"));
        let pinned = s.set_pinned(items[0].id, true).unwrap().unwrap();
        assert!(pinned.pinned);
    }

    #[test]
    fn source_app_is_persisted_and_preserved_for_unknown_duplicates() {
        let (_d, s) = open();
        let mut first = clip(1, "same content");
        first.source_app = Some("VS Code".into());
        let item = s.upsert(&first).unwrap().unwrap();
        assert_eq!(item.source_app.as_deref(), Some("VS Code"));
        assert_eq!(
            s.recent(10).unwrap()[0].source_app.as_deref(),
            Some("VS Code")
        );

        // 没有来源（例如本程序自己写回剪贴板）时不能抹掉上一次识别到的来源。
        let duplicate = clip(1, "same content");
        let item = s.upsert(&duplicate).unwrap().unwrap();
        assert_eq!(item.source_app.as_deref(), Some("VS Code"));

        let mut recopied = clip(1, "same content");
        recopied.source_app = Some("Chrome".into());
        let item = s.upsert(&recopied).unwrap().unwrap();
        assert_eq!(item.source_app.as_deref(), Some("Chrome"));
    }

    #[test]
    fn categories_persist_their_members() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("categories.db");
        let (category, item_id) = {
            let s = Store::open(&path).unwrap();
            let item = s.upsert(&clip(1, "categorize me")).unwrap().unwrap();
            let category = s.create_category("工作", 4, &[item.id]).unwrap();
            assert_eq!(s.categories().unwrap(), vec![category.clone()]);
            assert_eq!(s.category_items().unwrap(), vec![(category.id, item.id)]);
            (category, item.id)
        };
        let reopened = Store::open(&path).unwrap();
        assert_eq!(reopened.categories().unwrap(), vec![category.clone()]);
        assert_eq!(
            reopened.category_items().unwrap(),
            vec![(category.id, item_id)]
        );
        assert_eq!(reopened.categories().unwrap()[0].color, 4);
        assert!(reopened.set_category_color(category.id, 5).unwrap());
        assert_eq!(reopened.categories().unwrap()[0].color, 5);
        reopened.move_item_to_category(item_id, None).unwrap();
        assert!(reopened.category_items().unwrap().is_empty());
        reopened
            .move_item_to_category(item_id, Some(category.id))
            .unwrap();
        assert_eq!(
            reopened.category_items().unwrap(),
            vec![(category.id, item_id)]
        );
        assert!(reopened.rename_category(category.id, "工作二").unwrap());
        assert_eq!(reopened.categories().unwrap()[0].name, "工作二");
        assert_eq!(reopened.delete_category(category.id).unwrap(), Some(1));
        assert!(reopened.categories().unwrap().is_empty());
        assert!(reopened.category_items().unwrap().is_empty());
        assert!(reopened.recent(10).unwrap().is_empty());
        assert_eq!(reopened.delete_category(category.id).unwrap(), None);
        reopened.set_setting("enter_closes_window", "1").unwrap();
        assert_eq!(
            reopened.setting("enter_closes_window").unwrap().as_deref(),
            Some("1")
        );
    }

    #[test]
    fn deleting_category_also_deletes_its_member_items() {
        let (_d, s) = open();
        let kept = s.upsert(&clip(1, "keep me")).unwrap().unwrap();
        let removed = s.upsert(&clip(2, "delete with category")).unwrap().unwrap();
        let category = s.create_category("待删除分类", 3, &[removed.id]).unwrap();

        assert_eq!(s.delete_category(category.id).unwrap(), Some(1));
        assert!(s.categories().unwrap().is_empty());
        assert!(s.category_items().unwrap().is_empty());
        let remaining: Vec<i64> = s.recent(10).unwrap().into_iter().map(|it| it.id).collect();
        assert_eq!(remaining, vec![kept.id]);
    }
}
