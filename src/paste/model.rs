use std::collections::HashMap;

use gpui_kit::SharedString;

use crate::clipboard::{now_ms, preview_text};
use crate::store::{ClipCategory, ClipItem};

use super::layout::PAGE_SIZE;
use super::thumbs::ThumbCache;

/// 顶部筛选标签。搜索词与筛选是 AND 关系。
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Text,
    Link,
    Image,
    Pinned,
}

impl Filter {
    #[allow(dead_code)]
    pub const ALL: [Filter; 5] = [
        Filter::All,
        Filter::Text,
        Filter::Link,
        Filter::Image,
        Filter::Pinned,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Filter::All => "全部",
            Filter::Text => "文本",
            Filter::Link => "链接",
            Filter::Image => "图片",
            Filter::Pinned => "收藏",
        }
    }

    pub fn matches(self, item: &ClipItem) -> bool {
        match self {
            Filter::All => true,
            Filter::Text => matches!(
                kind_of(item),
                ClipKind::Text
                    | ClipKind::RichText
                    | ClipKind::Color
                    | ClipKind::Email
                    | ClipKind::Phone
                    | ClipKind::Path
                    | ClipKind::Json
            ),
            Filter::Link => kind_of(item) == ClipKind::Link,
            Filter::Image => kind_of(item) == ClipKind::Image,
            Filter::Pinned => item.pinned,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipKind {
    Text,
    RichText,
    Link,
    Image,
    Color,
    Email,
    Phone,
    Path,
    Json,
}

impl ClipKind {
    pub fn label(self) -> &'static str {
        match self {
            ClipKind::Text => "文本",
            ClipKind::RichText => "富文本",
            ClipKind::Link => "链接",
            ClipKind::Image => "图片",
            ClipKind::Color => "颜色",
            ClipKind::Email => "邮箱",
            ClipKind::Phone => "电话",
            ClipKind::Path => "路径",
            ClipKind::Json => "JSON",
        }
    }
}

/// 只把「整段内容就是一个链接」识别为链接卡片；带标题/正文的混合文本仍按文本处理。
pub fn is_url_text(text: &str) -> bool {
    let text = text.trim();
    (text.starts_with("http://") || text.starts_with("https://"))
        && text.len() > "https://".len()
        && !text.chars().any(char::is_whitespace)
}

/// 整段文本必须恰好是一种常见颜色写法（hex 或 rgb/rgba/hsl/hsla）。
fn is_color_text(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || text.contains(['\n', '\r']) {
        return false;
    }
    if let Some(hex) = text.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8)
            && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    let lower = text.to_ascii_lowercase();
    let rest = ["rgb(", "rgba(", "hsl(", "hsla("]
        .iter()
        .find_map(|prefix| lower.strip_prefix(prefix));
    let Some(rest) = rest else {
        return false;
    };
    let Some(body) = rest.strip_suffix(')') else {
        return false;
    };
    body.chars().any(|ch| ch.is_ascii_digit())
        && body
            .chars()
            .all(|ch| ch.is_ascii_digit() || matches!(ch, ' ' | ',' | '.' | '%' | '/' | '+' | '-'))
}

fn is_email_text(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty()
        || text.len() > 254
        || text.chars().any(char::is_whitespace)
        || text.matches('@').count() != 1
    {
        return false;
    }
    let Some((local, domain)) = text.split_once('@') else {
        return false;
    };
    const LOCAL_EXTRA: &str = ".!#$%&'*+/=?^_`{|}~-";
    if local.is_empty()
        || local.len() > 64
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || !local
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || LOCAL_EXTRA.contains(ch))
    {
        return false;
    }
    if domain.is_empty()
        || domain.len() > 253
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
        || !domain
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '.')
    {
        return false;
    }
    let Some((_, tld)) = domain.rsplit_once('.') else {
        return false;
    };
    tld.len() >= 2 && tld.chars().all(|ch| ch.is_ascii_alphabetic())
}

fn is_phone_text(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || text.contains(['\n', '\r']) {
        return false;
    }
    let mut digits = 0usize;
    for (index, ch) in text.chars().enumerate() {
        if ch.is_ascii_digit() {
            digits += 1;
        } else if matches!(ch, ' ' | '-' | '(' | ')' | '.') || (ch == '+' && index == 0) {
        } else {
            return false;
        }
    }
    (7..=15).contains(&digits)
}

fn is_path_text(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || text.contains(['\n', '\r']) || text.chars().any(char::is_control) {
        return false;
    }
    let bytes = text.as_bytes();
    let windows_drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let unc = text.starts_with("\\\\") && text.len() > 2;
    let unix = text.starts_with('/')
        && text.len() > 1
        && !text.starts_with("//")
        && text.chars().any(|ch| ch.is_ascii_alphanumeric());
    let home = text.starts_with("~/") || text.starts_with("~\\");
    windows_drive || unc || unix || home
}

fn is_json_text(text: &str) -> bool {
    let text = text.trim();
    (text.starts_with('{') || text.starts_with('['))
        && text.len() <= 1024 * 1024
        && serde_json::from_str::<serde_json::Value>(text).is_ok()
}

pub fn kind_of(item: &ClipItem) -> ClipKind {
    if item.image_png.is_some() {
        return ClipKind::Image;
    }
    let preview = preview_text(item);
    if is_url_text(&preview) {
        ClipKind::Link
    } else if is_color_text(&preview) {
        ClipKind::Color
    } else if is_email_text(&preview) {
        ClipKind::Email
    } else if is_phone_text(&preview) {
        ClipKind::Phone
    } else if is_path_text(&preview) {
        ClipKind::Path
    } else if is_json_text(&preview) {
        ClipKind::Json
    } else if item.html.is_some() {
        ClipKind::RichText
    } else {
        ClipKind::Text
    }
}

/// 置顶项永远排在前面；同组内按最近复制时间倒序。
pub fn sort_items(items: &mut [ClipItem]) {
    items.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.ts.cmp(&a.ts))
            .then_with(|| b.id.cmp(&a.id))
    });
}

/// 过滤后的绝对下标。预览缓存和类型标签都参与搜索。
pub fn filter_indices(
    items: &[ClipItem],
    previews: &HashMap<i64, SharedString>,
    query: &str,
    filter: Filter,
) -> Vec<usize> {
    let needle = query.trim().to_lowercase();
    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            if !filter.matches(item) {
                return None;
            }
            if needle.is_empty() {
                return Some(index);
            }
            let preview = previews
                .get(&item.id)
                .map(|value| value.as_ref())
                .unwrap_or("");
            let kind = kind_of(item).label();
            (preview.to_lowercase().contains(&needle) || kind.to_lowercase().contains(&needle))
                .then_some(index)
        })
        .collect()
}

/// 选中位置移动：clamp 不会回绕；空列表始终返回 0。
pub fn move_selection(cur: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    (cur as isize)
        .clamp(0, len as isize - 1)
        .saturating_add(delta)
        .clamp(0, len as isize - 1) as usize
}

/// 剪贴板窗口的全部视图状态。
pub struct PasteState {
    pub items: Vec<ClipItem>,
    pub previews: HashMap<i64, SharedString>,
    pub thumbs: ThumbCache,
    pub selected: usize,
    pub query: String,
    pub filter: Filter,
    pub categories: Vec<ClipCategory>,
    pub category_items: HashMap<i64, Vec<i64>>,
    pub active_category: Option<i64>,
    pub has_more: bool,
}

impl Default for PasteState {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            previews: HashMap::new(),
            thumbs: ThumbCache::default(),
            selected: 0,
            query: String::new(),
            filter: Filter::All,
            categories: Vec::new(),
            category_items: HashMap::new(),
            active_category: None,
            has_more: false,
        }
    }
}

impl PasteState {
    /// 每次打开面板都回到「剪贴板（未分类）+ 最新在前 + 无搜索词」。
    pub fn reset(&mut self, items: Vec<ClipItem>) {
        self.items = items;
        self.query.clear();
        self.filter = Filter::All;
        self.active_category = None;
        self.selected = 0;
        self.has_more = self.items.len() >= PAGE_SIZE;
        sort_items(&mut self.items);
        self.rebuild_previews();
    }

    pub fn rebuild_previews(&mut self) {
        self.previews = self
            .items
            .iter()
            .map(|item| (item.id, SharedString::from(preview_text(item))))
            .collect();
    }

    pub fn visible(&self) -> Vec<usize> {
        if let Some(category_id) = self.active_category {
            let Some(allowed) = self.category_items.get(&category_id) else {
                return Vec::new();
            };
            return filter_indices(&self.items, &self.previews, &self.query, Filter::All)
                .into_iter()
                .filter(|&index| allowed.contains(&self.items[index].id))
                .collect();
        }
        let candidates = filter_indices(&self.items, &self.previews, &self.query, self.filter);
        if self.categories.is_empty() {
            return candidates;
        }
        // 默认的「剪贴板」分类是未分类收件箱：已拖进自定义分类的条目不再出现。
        candidates
            .into_iter()
            .filter(|&index| {
                let id = self.items[index].id;
                !self
                    .category_items
                    .values()
                    .any(|members| members.contains(&id))
            })
            .collect()
    }

    pub fn selected_abs(&self) -> Option<usize> {
        self.visible().get(self.selected).copied()
    }

    pub fn selected_id(&self) -> Option<i64> {
        self.selected_item().map(|item| item.id)
    }

    pub fn selected_item(&self) -> Option<&ClipItem> {
        self.selected_abs().map(|index| &self.items[index])
    }

    pub fn preview_of(&self, item: &ClipItem) -> SharedString {
        self.previews
            .get(&item.id)
            .cloned()
            .unwrap_or_else(|| SharedString::from(preview_text(item)))
    }

    pub fn clamp_selection(&mut self) {
        let len = self.visible().len();
        self.selected = if len == 0 {
            0
        } else {
            self.selected.min(len - 1)
        };
    }

    /// 重排并尽量让 `preferred_id` 保持选中；找不到时再按位置 clamp。
    pub fn reindex_preserving(&mut self, preferred_id: Option<i64>) {
        sort_items(&mut self.items);
        self.rebuild_previews();
        let visible = self.visible();
        if let Some(id) = preferred_id
            && let Some(position) = visible.iter().position(|&abs| self.items[abs].id == id)
        {
            self.selected = position;
            return;
        }
        self.clamp_selection();
    }

    pub fn select_id(&mut self, id: i64) -> bool {
        let visible = self.visible();
        if let Some(position) = visible.iter().position(|&abs| self.items[abs].id == id) {
            self.selected = position;
            true
        } else {
            false
        }
    }

    pub fn select_filter(&mut self, filter: Filter) {
        self.filter = filter;
        self.active_category = None;
        self.selected = 0;
    }

    pub fn select_category(&mut self, category_id: i64) {
        self.active_category = Some(category_id);
        self.selected = 0;
    }

    pub fn cycle_category(&mut self, forward: bool) {
        let current = if let Some(category_id) = self.active_category {
            self.categories
                .iter()
                .position(|category| category.id == category_id)
                .map(|index| 1 + index)
        } else {
            Some(0)
        };
        let total = 1 + self.categories.len();
        let Some(mut position) = current else {
            self.select_filter(Filter::All);
            return;
        };
        if forward {
            position = (position + 1) % total;
        } else {
            position = (position + total - 1) % total;
        }
        if position == 0 {
            self.select_filter(Filter::All);
        } else if let Some(category_id) = self
            .categories
            .get(position - 1)
            .map(|category| category.id)
        {
            self.select_category(category_id);
        }
    }

    pub fn set_categories(&mut self, categories: Vec<ClipCategory>, links: Vec<(i64, i64)>) {
        self.categories = categories;
        self.category_items.clear();
        for (category_id, item_id) in links {
            self.category_items
                .entry(category_id)
                .or_default()
                .push(item_id);
        }
    }

    pub fn move_item_membership(&mut self, item_id: i64, target: Option<i64>) {
        for members in self.category_items.values_mut() {
            members.retain(|member| *member != item_id);
        }
        if let Some(category_id) = target {
            self.category_items
                .entry(category_id)
                .or_default()
                .push(item_id);
        }
        self.clamp_selection();
    }

    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
        self.selected = 0;
    }

    pub fn move_selection_by(&mut self, delta: isize) -> usize {
        let len = self.visible().len();
        self.selected = move_selection(self.selected, delta, len);
        self.selected
    }

    /// 后台捕获到新记录时同步到已打开的面板。
    pub fn apply_new(&mut self, item: ClipItem) {
        let keep = self.selected_id();
        self.items.retain(|existing| existing.id != item.id);
        self.items.push(item);
        self.reindex_preserving(keep);
    }

    /// 置顶/取消置顶后在本地更新并保持该条目选中。
    pub fn replace_item(&mut self, item: ClipItem) {
        let keep = Some(item.id);
        if let Some(existing) = self.items.iter_mut().find(|it| it.id == item.id) {
            *existing = item;
        }
        self.reindex_preserving(keep);
    }

    /// 删除条目；若删的是选中项，选中位置自然落到下一条（末尾则 clamp 到前一条）。
    pub fn remove_item(&mut self, id: i64) {
        self.remove_items(&[id]);
    }

    /// 批量删除条目（例如删除整个分类时），同时清理所有分类成员关系并只重排一次。
    pub fn remove_items(&mut self, ids: &[i64]) {
        if ids.is_empty() {
            return;
        }
        let was_selected = self.selected_id().is_some_and(|id| ids.contains(&id));
        let keep = if was_selected {
            None
        } else {
            self.selected_id()
        };
        self.items.retain(|item| !ids.contains(&item.id));
        self.previews.retain(|id, _| !ids.contains(id));
        for members in self.category_items.values_mut() {
            members.retain(|member| !ids.contains(member));
        }
        if was_selected {
            self.reindex_preserving(None);
        } else {
            self.reindex_preserving(keep);
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.previews.clear();
        self.thumbs.clear();
        self.selected = 0;
        self.query.clear();
        self.filter = Filter::All;
        self.active_category = None;
        self.has_more = false;
    }

    #[cfg(test)]
    pub fn counts(&self) -> [(Filter, usize); 5] {
        Filter::ALL.map(|filter| {
            let count = self
                .items
                .iter()
                .filter(|item| filter.matches(item))
                .count();
            (filter, count)
        })
    }
}

/// 相对时间，避免为一个面板引入完整的日期时区依赖。
pub fn format_age(ts_ms: i64, now_ms: i64) -> String {
    let seconds = ((now_ms - ts_ms).max(0) / 1000) as u64;
    if seconds < 60 {
        "刚刚".to_string()
    } else if seconds < 3600 {
        format!("{} 分钟前", seconds / 60)
    } else if seconds < 86_400 {
        format!("{} 小时前", seconds / 3600)
    } else {
        let days = seconds / 86_400;
        if days < 7 {
            format!("{days} 天前")
        } else if days < 30 {
            format!("{} 周前", days / 7)
        } else if days < 365 {
            format!("{} 个月前", days / 30)
        } else {
            format!("{} 年前", days / 365)
        }
    }
}

pub fn current_time_ms() -> i64 {
    now_ms()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ClipItem;

    fn item(id: i64, ts: i64, text: &str) -> ClipItem {
        ClipItem {
            id,
            ts,
            hash: id as u64,
            text: Some(text.to_string()),
            html: None,
            image_png: None,
            pinned: false,
            source_app: None,
        }
    }

    fn state(items: Vec<ClipItem>) -> PasteState {
        let mut state = PasteState::default();
        state.reset(items);
        state
    }

    #[test]
    fn filter_tabs_split_types_and_pins() {
        let mut link = item(2, 20, "https://example.com/a");
        let mut image = item(3, 30, "");
        image.text = None;
        image.image_png = Some(vec![1, 2, 3]);
        let mut rich = item(4, 40, "Hello");
        rich.html = Some("<b>Hello</b> world".to_string());
        let plain = item(1, 10, "plain text");
        link.pinned = true;
        let s = state(vec![plain, link, image, rich]);
        assert_eq!(
            s.counts(),
            [
                (Filter::All, 4),
                (Filter::Text, 2),
                (Filter::Link, 1),
                (Filter::Image, 1),
                (Filter::Pinned, 1),
            ]
        );
        let mut links_only = PasteState::default();
        links_only.reset(s.items.to_vec());
        links_only.select_filter(Filter::Link);
        assert_eq!(links_only.visible().len(), 1);
        assert_eq!(
            links_only.selected_item().unwrap().text.as_deref(),
            Some("https://example.com/a")
        );
        let mut pinned_only = PasteState::default();
        pinned_only.reset(s.items.to_vec());
        pinned_only.select_filter(Filter::Pinned);
        assert_eq!(pinned_only.visible().len(), 1);
        assert!(pinned_only.items[pinned_only.visible()[0]].pinned);
    }

    #[test]
    fn url_detection_requires_whole_trimmed_value() {
        assert!(is_url_text("https://example.com/path?q=1"));
        assert!(is_url_text("  http://localhost:8080  "));
        assert!(!is_url_text("see https://example.com"));
        assert!(!is_url_text("https://example.com two words"));
        assert!(!is_url_text("https://"));
        assert!(!is_url_text("https://example.com\nnext line"));
    }

    #[test]
    fn automatic_kinds_recognize_color_email_phone_path_and_json() {
        let cases = [
            ("#ff5733", ClipKind::Color),
            (" #F3A ", ClipKind::Color),
            ("rgb(255, 87, 51)", ClipKind::Color),
            ("hsl(12 80% 50%)", ClipKind::Color),
            ("dev@example.com", ClipKind::Email),
            ("first.last+tag@sub.example.co.uk", ClipKind::Email),
            ("+86 138-0013-8000", ClipKind::Phone),
            ("13800138000", ClipKind::Phone),
            (r"C:\Users\me\note.txt", ClipKind::Path),
            ("/home/me/note.txt", ClipKind::Path),
            (r"\\server\share\file.txt", ClipKind::Path),
            (r#"{"theme":"dark","n":2}"#, ClipKind::Json),
            ("[1, 2, 3]", ClipKind::Json),
        ];
        for (index, (text, expected)) in cases.into_iter().enumerate() {
            let item = item(index as i64 + 1, index as i64, text);
            assert_eq!(kind_of(&item), expected, "{text}");
        }
        let color = item(21, 1, "#ff5733");
        let email = item(22, 2, "dev@example.com");
        assert!(Filter::Text.matches(&color));
        assert!(Filter::Text.matches(&email));
    }

    #[test]
    fn automatic_kinds_reject_partial_or_ambiguous_text() {
        for text in [
            "#ggg",
            "#ff573",
            "color: #ff5733",
            "rgb(1, two, 3)",
            "mail me at dev@example.com",
            "dev@example",
            "12345",
            "order 13800138000",
            "see C:\\Users\\me\\note.txt",
            r#"not json {"a":1}"#,
        ] {
            assert_eq!(kind_of(&item(31, 1, text)), ClipKind::Text, "{text}");
        }
        assert_eq!(kind_of(&item(32, 1, "https://example.com")), ClipKind::Link);
    }

    #[test]
    fn pinned_items_sort_first_and_keep_time_order_in_groups() {
        let mut a = item(1, 10, "old pin");
        a.pinned = true;
        let b = item(2, 30, "newest");
        let c = item(3, 20, "middle");
        let mut items = vec![c, b, a];
        sort_items(&mut items);
        let order: Vec<_> = items.iter().map(|it| it.id).collect();
        assert_eq!(order, vec![1, 2, 3]);
    }

    #[test]
    fn search_is_case_insensitive_and_combines_with_filter() {
        let items = vec![
            item(1, 10, "Hello World"),
            item(2, 20, "rust code"),
            item(3, 30, "https://hello.example"),
        ];
        let mut s = state(items);
        s.set_query("HELLO");
        assert_eq!(s.visible().len(), 2);
        s.select_filter(Filter::Link);
        assert_eq!(s.visible().len(), 1);
        assert_eq!(s.selected_item().unwrap().id, 3);
        s.set_query("zzz");
        assert!(s.visible().is_empty());
        s.selected = 9;
        s.clamp_selection();
        assert_eq!(s.selected, 0);
        assert!(s.selected_item().is_none());
    }

    #[test]
    fn search_can_match_kind_label() {
        let mut img = item(5, 50, "");
        img.text = None;
        img.image_png = Some(vec![0; 4]);
        let mut s = state(vec![item(1, 10, "note"), img]);
        s.set_query("图片");
        assert_eq!(s.visible().len(), 1);
        assert_eq!(s.selected_item().unwrap().id, 5);
    }

    #[test]
    fn move_selection_clamps_without_wrapping() {
        assert_eq!(move_selection(0, -1, 5), 0);
        assert_eq!(move_selection(4, 1, 5), 4);
        assert_eq!(move_selection(2, 1, 5), 3);
        assert_eq!(move_selection(0, 1, 0), 0);
    }

    #[test]
    fn category_cycle_wraps_in_both_directions() {
        let mut s = PasteState::default();
        s.set_categories(
            vec![
                ClipCategory {
                    id: 1,
                    name: "工作".into(),
                    color: 0,
                },
                ClipCategory {
                    id: 2,
                    name: "生活".into(),
                    color: 1,
                },
            ],
            vec![],
        );
        s.cycle_category(true);
        assert_eq!(s.active_category, Some(1));
        s.cycle_category(true);
        assert_eq!(s.active_category, Some(2));
        s.cycle_category(true);
        assert_eq!(s.active_category, None);
        assert_eq!(s.filter, Filter::All);

        s.cycle_category(false);
        assert_eq!(s.active_category, Some(2));
        s.cycle_category(true);
        assert_eq!(s.active_category, None);
        assert_eq!(s.filter, Filter::All);
    }

    #[test]
    fn moved_item_leaves_clipboard_inbox_and_enters_target_category() {
        let mut s = state(vec![item(1, 10, "a"), item(2, 20, "b")]);
        s.set_categories(
            vec![ClipCategory {
                id: 7,
                name: "工作".into(),
                color: 0,
            }],
            vec![],
        );
        assert_eq!(s.visible().len(), 2);

        s.move_item_membership(1, Some(7));
        assert_eq!(s.visible().len(), 1);
        assert_eq!(s.items[s.visible()[0]].id, 2);

        s.select_category(7);
        assert_eq!(s.visible().len(), 1);
        assert_eq!(s.items[s.visible()[0]].id, 1);

        s.move_item_membership(1, None);
        assert!(s.visible().is_empty());
        s.select_filter(Filter::All);
        assert_eq!(s.visible().len(), 2);
    }

    #[test]
    fn reindex_preserves_the_same_item_after_pin_moves_it() {
        let mut s = state(vec![item(1, 10, "a"), item(2, 20, "b"), item(3, 30, "c")]);
        s.select_id(1);
        let before = s.selected;
        let mut updated = s.items.iter().find(|it| it.id == 1).unwrap().clone();
        updated.pinned = true;
        s.replace_item(updated);
        assert_eq!(s.selected_item().unwrap().id, 1);
        assert_ne!(s.selected, before);
        assert_eq!(s.visible()[s.selected], 0); // pinned 1 is now at absolute index 0
    }

    #[test]
    fn deleting_selected_item_selects_the_next_neighbour() {
        let mut s = state(vec![item(1, 10, "a"), item(2, 20, "b"), item(3, 30, "c")]);
        s.select_id(3);
        assert_eq!(s.selected, 0);
        s.move_selection_by(1); // 选中 2
        assert_eq!(s.selected_item().unwrap().id, 2);
        s.remove_item(2);
        assert_eq!(s.selected_item().unwrap().id, 1); // 原位置的后一条
        s.remove_item(1);
        assert_eq!(s.selected_item().unwrap().id, 3);
        s.remove_item(3);
        assert!(s.selected_item().is_none());
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn removing_items_clears_category_members_and_keeps_surviving_selection() {
        let mut s = state(vec![item(1, 10, "a"), item(2, 20, "b"), item(3, 30, "c")]);
        s.set_categories(
            vec![crate::store::ClipCategory {
                id: 7,
                name: "待删除".to_string(),
                color: 0,
            }],
            vec![(7, 2)],
        );
        s.select_filter(Filter::All);
        s.select_id(1);

        s.remove_items(&[2]);

        assert_eq!(
            s.items.iter().map(|it| it.id).collect::<Vec<_>>(),
            vec![3, 1]
        );
        assert_eq!(s.selected_id(), Some(1));
        assert!(s.category_items.get(&7).unwrap().is_empty());
    }

    #[test]
    fn pinned_filter_unpins_gracefully() {
        let mut a = item(1, 10, "a");
        a.pinned = true;
        let mut s = state(vec![a, item(2, 20, "b")]);
        s.select_filter(Filter::Pinned);
        assert_eq!(s.selected_item().unwrap().id, 1);
        let mut updated = s.items[0].clone();
        updated.pinned = false;
        s.replace_item(updated);
        assert!(s.visible().is_empty());
        assert_eq!(s.selected, 0);
    }

    #[test]
    fn age_formatting_covers_units() {
        let now = 1_000_000_000_000i64;
        assert_eq!(format_age(now - 10_000, now), "刚刚");
        assert_eq!(format_age(now - 3 * 60_000, now), "3 分钟前");
        assert_eq!(format_age(now - 5 * 3_600_000, now), "5 小时前");
        assert_eq!(format_age(now - 2 * 86_400_000, now), "2 天前");
        assert_eq!(format_age(now - 14 * 86_400_000, now), "2 周前");
        assert_eq!(format_age(now - 90 * 86_400_000, now), "3 个月前");
        assert_eq!(format_age(now - 800 * 86_400_000, now), "2 年前");
        assert_eq!(format_age(now + 50_000, now), "刚刚");
    }

    #[test]
    fn huge_preview_is_not_lowercased_per_query_side_effect() {
        // 回归：过滤不应修改原预览或切坏 UTF-8 边界。
        let mut s = state(vec![item(1, 10, "中文 MixedCase"), item(2, 20, "other")]);
        s.set_query("mixedcase");
        assert_eq!(s.visible().len(), 1);
        let matched = s.visible()[0];
        assert_eq!(s.preview_of(&s.items[matched]).as_ref(), "中文 MixedCase");
    }
}
