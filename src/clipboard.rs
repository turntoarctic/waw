use crate::store::{ClipItem, NewClip};
use std::sync::{Mutex, MutexGuard, OnceLock};

pub const MAX_ITEM_BYTES: usize = 10 * 1024 * 1024;

static CLIPBOARD_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

/// Windows 的剪贴板同一时间只能安全地由一个线程操作：后台轮询的读取
/// 与面板的回车/双击写回必须串行，否则 arboard 的图片写入会在
/// `SetClipboardData` 时报 1418「线程没有打开的剪贴板」。
pub fn lock_clipboard() -> MutexGuard<'static, ()> {
    CLIPBOARD_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 一次剪贴板采样（RGBA 图片未编码）
pub struct Sampled {
    pub text: Option<String>,
    pub html: Option<String>,
    pub image: Option<(u32, u32, Vec<u8>)>,
}

pub fn strip_html(s: &str) -> String {
    // 原位扫描（不复制 lowercase 副本——其字节长度可能与原文不同导致偏移错位）：
    // 跳过 <...> 标签；script/style 块连同内容一起跳过（ASCII 大小写不敏感）
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let is_script = starts_with_ci(&bytes[i..], b"<script");
            let is_style = starts_with_ci(&bytes[i..], b"<style");
            if is_script || is_style {
                let close: &[u8] = if is_script { b"</script>" } else { b"</style>" };
                match lower_find(&bytes[i..], close) {
                    Some(end) => {
                        i += end + close.len();
                        continue;
                    }
                    None => break, // 未闭合块：剩余内容全部丢弃
                }
            }
            match bytes[i..].iter().position(|&b| b == b'>') {
                Some(end) => {
                    i += end + 1;
                    continue;
                }
                None => break, // 未闭合标签：丢弃剩余
            }
        }
        // 找到下一个 '<' 之前的原文片段
        let next = bytes[i..].iter().position(|&b| b == b'<').map(|p| i + p);
        let end = next.unwrap_or(bytes.len());
        out.push_str(&s[i..end]);
        i = end;
    }
    // 解常见实体
    let out = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'");
    // 压空白
    let mut collapsed = String::with_capacity(out.len());
    let mut last_ws = false;
    for ch in out.chars() {
        if ch.is_whitespace() {
            if !last_ws {
                collapsed.push(' ');
            }
            last_ws = true;
        } else {
            collapsed.push(ch);
            last_ws = false;
        }
    }
    collapsed.trim().to_string()
}

/// ASCII 大小写不敏感地找 needle 在 hay 中的字节偏移
fn lower_find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    (0..=hay.len().saturating_sub(needle.len())).find(|&off| starts_with_ci(&hay[off..], needle))
}

/// ASCII 大小写不敏感前缀比较
fn starts_with_ci(hay: &[u8], needle: &[u8]) -> bool {
    hay.len() >= needle.len()
        && hay[..needle.len()]
            .iter()
            .zip(needle)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
}

fn primary<'a>(s: &'a Sampled) -> Primary<'a> {
    if let Some(html) = &s.html {
        Primary::Html(html)
    } else if let Some(text) = &s.text {
        Primary::Text(text)
    } else {
        Primary::Image(s.image.as_ref().unwrap())
    }
}

enum Primary<'a> {
    Html(&'a String),
    Text(&'a String),
    Image(&'a (u32, u32, Vec<u8>)),
}

pub fn preview_text(item: &ClipItem) -> String {
    if let Some(html) = &item.html {
        strip_html(html)
    } else if let Some(text) = &item.text {
        text.clone()
    } else {
        "[图片]".into()
    }
}

pub fn content_hash(s: &Sampled) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    match primary(s) {
        Primary::Html(h) => {
            "html".hash(&mut hasher);
            h.hash(&mut hasher);
        }
        Primary::Text(t) => {
            "text".hash(&mut hasher);
            t.hash(&mut hasher);
        }
        Primary::Image((w, h, rgba)) => {
            "image".hash(&mut hasher);
            w.hash(&mut hasher);
            h.hash(&mut hasher);
            rgba.hash(&mut hasher);
        }
    }
    hasher.finish()
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let img = image::RgbaImage::from_raw(w, h, rgba.to_vec())?;
    let mut buf = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(img)
        .write_to(&mut buf, image::ImageFormat::Png)
        .ok()?;
    Some(buf.into_inner())
}

pub fn classify(last_hash: Option<u64>, s: &Sampled) -> Option<NewClip> {
    let hash = content_hash(s);
    if Some(hash) == last_hash {
        return None;
    }
    let image_png = match &s.image {
        Some((w, h, rgba)) => encode_png(*w, *h, rgba).filter(|png| png.len() <= MAX_ITEM_BYTES),
        None => None,
    };
    if s.text.is_none() && s.html.is_none() && image_png.is_none() {
        return None;
    }
    Some(NewClip {
        ts: now_ms(),
        hash,
        text: s.text.clone(),
        html: s.html.clone(),
        image_png,
        source_app: None,
    })
}

fn sample(cb: &mut arboard::Clipboard) -> Option<Sampled> {
    match cb.get().text() {
        Ok(text) => Some(Sampled {
            text: Some(text),
            html: cb.get().html().ok(),
            image: None,
        }),
        Err(arboard::Error::ContentNotAvailable) => match cb.get().image() {
            Ok(img) => Some(Sampled {
                text: None,
                html: None,
                image: Some((img.width as u32, img.height as u32, img.bytes.into_owned())),
            }),
            Err(_) => None,
        },
        Err(_) => None, // 剪贴板被占用等：本轮放弃
    }
}

fn sample_locked(cb: &mut arboard::Clipboard) -> Option<Sampled> {
    let _clipboard_guard = lock_clipboard();
    sample(cb)
}

pub fn spawn_poller(
    pause: std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> std::sync::mpsc::Receiver<NewClip> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut cb = loop {
            match arboard::Clipboard::new() {
                Ok(c) => break c,
                Err(_) => std::thread::sleep(std::time::Duration::from_secs(1)),
            }
        };
        let mut last_hash: Option<u64> = None;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(300));
            if pause.load(std::sync::atomic::Ordering::Relaxed) {
                continue;
            }
            // 双重采样：两次读到同一内容才认定剪贴板稳定（防 text/html 两轮读取间被并发写入撕裂）
            let Some(s1) = sample_locked(&mut cb) else {
                continue;
            };
            std::thread::sleep(std::time::Duration::from_millis(80));
            let Some(s2) = sample_locked(&mut cb) else {
                continue;
            };
            let hash = content_hash(&s2);
            if content_hash(&s1) != hash || Some(hash) == last_hash {
                continue;
            }
            if let Some(mut nc) = classify(last_hash, &s2) {
                // 在剪贴板稳定后立刻记录来源：优先剪贴板所有者窗口，
                // 取不到时退回当前前台窗口，见 platform::clipboard_source_app。
                nc.source_app = crate::platform::clipboard_source_app();
                last_hash = Some(hash);
                let _ = tx.send(nc);
            } else {
                // 内容见过但被拒收（如超限大图）：标记已见，避免每轮重复哈希+PNG编码
                last_hash = Some(hash);
            }
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_html_handles_entities_script_and_unclosed_tags() {
        let out = strip_html("<p>a&amp;b</p><script>x</script>未闭合<div>c");
        assert!(out.contains("a&b"));
        assert!(!out.contains('x'));
        assert!(!out.contains('<'));
        assert!(out.contains("未闭合"));
    }

    #[test]
    fn strip_html_case_shift_before_script_does_not_leak_block() {
        // İ 小写化后字节长度变化（2→3），旧实现靠 to_lowercase 对齐偏移会让 script 内容漏进预览
        let out = strip_html("İ<a>ı</a><script>bad()</script>tail");
        assert!(!out.contains("bad"), "script content leaked: {out}");
        assert!(out.contains("tail"));
    }

    #[test]
    fn content_hash_stable_and_distinct_per_primary_format() {
        let t = Sampled {
            text: Some("hi".into()),
            html: None,
            image: None,
        };
        let h = Sampled {
            text: None,
            html: Some("<b>hi</b>".into()),
            image: None,
        };
        let i = Sampled {
            text: None,
            html: None,
            image: Some((1, 1, vec![1, 2, 3, 4])),
        };
        assert_eq!(content_hash(&t), content_hash(&t));
        assert_ne!(content_hash(&t), content_hash(&h));
        assert_ne!(content_hash(&t), content_hash(&i));
        assert_ne!(content_hash(&h), content_hash(&i));
    }

    #[test]
    fn classify_dedupes_and_keeps_both_formats() {
        let s = Sampled {
            text: Some("hello".into()),
            html: Some("<b>hello</b>".into()),
            image: None,
        };
        let h = content_hash(&s);
        assert!(classify(Some(h), &s).is_none());
        let nc = classify(None, &s).unwrap();
        assert_eq!(nc.hash, h);
        assert_eq!(nc.text.as_deref(), Some("hello"));
        assert_eq!(nc.html.as_deref(), Some("<b>hello</b>"));
    }

    #[test]
    fn classify_drops_oversized_image() {
        // 伪随机填充（不可压缩），1700*1700*4 ≈ 11.6MB，PNG 后仍 >10MB
        let mut seed = 0x1234_5678u32;
        let data: Vec<u8> = (0..1700 * 1700 * 4)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 24) as u8
            })
            .collect();
        let big = Sampled {
            text: None,
            html: None,
            image: Some((1700, 1700, data)),
        };
        // spec：超 10MB 跳过不存 —— 纯图片超限 => 整条 None
        assert!(classify(None, &big).is_none());
        // 带文本的超限图片 => 保留文本部分，图片丢弃
        let mixed = Sampled {
            text: Some("note".into()),
            html: None,
            image: big.image,
        };
        let nc = classify(None, &mixed).unwrap();
        assert!(nc.image_png.is_none());
        assert_eq!(nc.text.as_deref(), Some("note"));
        // 小图正常入库
        let small = Sampled {
            text: None,
            html: None,
            image: Some((2, 2, vec![1; 16])),
        };
        assert!(classify(None, &small).unwrap().image_png.is_some());
    }

    #[test]
    fn preview_of_html_has_no_tags() {
        let item = ClipItem {
            id: 1,
            ts: 0,
            hash: 0,
            text: None,
            html: Some("<b>hi</b> world".into()),
            image_png: None,
            pinned: false,
            source_app: None,
        };
        assert_eq!(preview_text(&item), "hi world");
    }
}
