use std::path::Path;

/// 一次复制捕获的内容（来自轮询线程，去重键 = hash）
pub struct NewClip {
    pub ts: i64,
    pub hash: u64,
    pub text: Option<String>,
    pub html: Option<String>,
    pub image_png: Option<Vec<u8>>,
}

/// 一条历史记录
pub struct ClipItem {
    pub id: i64,
    pub ts: i64,
    pub hash: u64,
    pub text: Option<String>,
    pub html: Option<String>,
    pub image_png: Option<Vec<u8>>,
}

pub struct Store {
    conn: rusqlite::Connection,
}

impl Store {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let conn = rusqlite::Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS items (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 ts INTEGER NOT NULL,
                 hash INTEGER NOT NULL,
                 text TEXT,
                 html TEXT,
                 image BLOB
             );",
        )?;
        Ok(Self { conn })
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
            let newest: i64 = self.conn.query_row(
                "SELECT ts FROM items ORDER BY ts DESC LIMIT 1",
                [],
                |r| r.get(0),
            )?;
            if newest == n.ts {
                return Ok(None);
            }
            self.conn
                .execute("UPDATE items SET ts = ?1 WHERE id = ?2", [n.ts, id])?;
            return Ok(Some(self.by_id(id)?));
        }
        self.conn.execute(
            "INSERT INTO items (ts, hash, text, html, image) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![n.ts, n.hash as i64, n.text, n.html, n.image_png],
        )?;
        Ok(Some(self.by_id(self.conn.last_insert_rowid())?))
    }

    fn by_id(&self, id: i64) -> rusqlite::Result<ClipItem> {
        self.conn.query_row(
            "SELECT id, ts, hash, text, html, image FROM items WHERE id = ?1",
            [id],
            row_to_item,
        )
    }

    pub fn recent(&self, limit: i64) -> rusqlite::Result<Vec<ClipItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ts, hash, text, html, image FROM items ORDER BY ts DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], row_to_item)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn older_than(&self, ts: i64, limit: i64) -> rusqlite::Result<Vec<ClipItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ts, hash, text, html, image FROM items WHERE ts < ?1 ORDER BY ts DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map([ts, limit], row_to_item)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn clear(&self) -> rusqlite::Result<usize> {
        self.conn.execute("DELETE FROM items", [])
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
}
