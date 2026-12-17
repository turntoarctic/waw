use crate::store::{ClipItem, NewClip};

pub const MAX_ITEM_BYTES: usize = 10 * 1024 * 1024;

/// 一次剪贴板采样（RGBA 图片未编码）
pub struct Sampled {
    pub text: Option<String>,
    pub html: Option<String>,
    pub image: Option<(u32, u32, Vec<u8>)>,
}

pub fn strip_html(s: &str) -> String {
    // 先去掉 script/style 块（内容不应出现在预览里），再剥标签
    let mut no_block = String::with_capacity(s.len());
    let lower = s.to_lowercase();
    for block in ["<script", "<style"] {
        let _ = block;
    }
    let mut rest: &str = &lower; // 只用于找边界；输出仍取原文片段
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    let bytes = s.as_bytes();
    // 逐字符扫描：跳过 <...> 标签，script/style 块连同内容一起跳过
    let lower_bytes = lower.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            // 找块起点
            let is_script = lower_bytes[i..].starts_with(b"<script");
            let is_style = lower_bytes[i..].starts_with(b"<style");
            if is_script || is_style {
                let close = if is_script { "</script>" } else { "</style>" };
                match lower[i..].find(close) {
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
    let _ = (&no_block, rest);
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
    })
}

pub fn spawn_poller(pause: std::sync::Arc<std::sync::atomic::AtomicBool>) -> std::sync::mpsc::Receiver<NewClip> {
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
            let sampled = match cb.get().text() {
                Ok(text) => Sampled { text: Some(text), html: cb.get().html().ok(), image: None },
                Err(arboard::Error::ContentNotAvailable) => match cb.get().image() {
                    Ok(img) => Sampled {
                        text: None,
                        html: None,
                        image: Some((img.width as u32, img.height as u32, img.bytes.into_owned())),
                    },
                    Err(_) => continue,
                },
                Err(_) => continue, // 剪贴板被占用等：跳过本轮
            };
            if let Some(nc) = classify(last_hash, &sampled) {
                last_hash = Some(nc.hash);
                let _ = tx.send(nc);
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
    fn content_hash_stable_and_distinct_per_primary_format() {
        let t = Sampled { text: Some("hi".into()), html: None, image: None };
        let h = Sampled { text: None, html: Some("<b>hi</b>".into()), image: None };
        let i = Sampled { text: None, html: None, image: Some((1, 1, vec![1, 2, 3, 4])) };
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
        let big = Sampled { text: None, html: None, image: Some((1700, 1700, data)) };
        // spec：超 10MB 跳过不存 —— 纯图片超限 => 整条 None
        assert!(classify(None, &big).is_none());
        // 带文本的超限图片 => 保留文本部分，图片丢弃
        let mixed = Sampled { text: Some("note".into()), html: None, image: big.image };
        let nc = classify(None, &mixed).unwrap();
        assert!(nc.image_png.is_none());
        assert_eq!(nc.text.as_deref(), Some("note"));
        // 小图正常入库
        let small = Sampled { text: None, html: None, image: Some((2, 2, vec![1; 16])) };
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
        };
        assert_eq!(preview_text(&item), "hi world");
    }
}

#[cfg(test)]
mod probe2 {
    #[test]
    fn probe2_png_size() {
        let mut seed = 0x1234_5678u32;
        let data: Vec<u8> = (0..1700 * 1700 * 4)
            .map(|_| { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 24) as u8 })
            .collect();
        eprintln!("PROBE2 raw={} uniq_sample={:02X?}", data.len(), &data[..16]);
        let png = super::encode_png(1700, 1700, &data).unwrap();
        eprintln!("PROBE2 png len = {}", png.len());
    }
}
