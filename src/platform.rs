pub fn build_cf_html(html: &str) -> String {
    let pre = "<html><body><!--StartFragment-->";
    let post = "<!--EndFragment--></body></html>";
    // 第一轮：0 占位量出头长（各偏移固定 10 位，头长与占位值无关）
    let header = format!(
        "Version:0.9\r\nStartHTML:{:010}\r\nEndHTML:{:010}\r\nStartFragment:{:010}\r\nEndFragment:{:010}\r\n",
        0, 0, 0, 0
    );
    let h = header.len();
    let start_html = h;
    let end_html = h + pre.len() + html.len() + post.len();
    let start_frag = h + pre.len();
    let end_frag = start_frag + html.len();
    format!(
        "Version:0.9\r\nStartHTML:{start_html:010}\r\nEndHTML:{end_html:010}\r\nStartFragment:{start_frag:010}\r\nEndFragment:{end_frag:010}\r\n{pre}{html}{post}"
    )
}

#[cfg(windows)]
mod imp {
    use std::ptr;

    use super::build_cf_html;
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    fn alloc_bytes(bytes: &[u8]) -> windows::core::Result<HANDLE> {
        unsafe {
            let h: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, bytes.len() + 1)?;
            let dst = GlobalLock(h) as *mut u8;
            if !dst.is_null() {
                ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
                // 常规做法：字符串数据以 0 结尾
                *dst.add(bytes.len()) = 0;
                let _ = GlobalUnlock(h);
            }
            Ok(HANDLE(h.0))
        }
    }

    pub fn write_clipboard_multi(text: Option<&str>, html: Option<&str>) -> anyhow::Result<()> {
        unsafe {
            let mut opened = false;
            for _ in 0..5 {
                if OpenClipboard(None).is_ok() {
                    opened = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            anyhow::ensure!(opened, "OpenClipboard failed (busy)");
            let result = (|| -> anyhow::Result<()> {
                let _ = EmptyClipboard();
                if let Some(text) = text {
                    let wide: Vec<u8> = text
                        .encode_utf16()
                        .chain(std::iter::once(0))
                        .flat_map(|u| u.to_le_bytes())
                        .collect();
                    let h = alloc_bytes(&wide)?;
                    SetClipboardData(CF_UNICODETEXT.0 as u32, Some(h))?;
                }
                if let Some(html) = html {
                    let fmt = RegisterClipboardFormatW(windows::core::w!("HTML Format"));
                    let cf = build_cf_html(html);
                    let h = alloc_bytes(cf.as_bytes())?;
                    SetClipboardData(fmt, Some(h))?;
                }
                Ok(())
            })();
            let _ = CloseClipboard();
            result
        }
    }
}

#[cfg(windows)]
pub use imp::write_clipboard_multi;

#[cfg(target_os = "macos")]
mod imp {
    // shortcut: mac 路径未经真机验证, 有 mac 机器时手动验证
    pub fn write_clipboard_multi(text: Option<&str>, html: Option<&str>) -> anyhow::Result<()> {
        // NSPasteboard generalPasteboard: declareTypes [NSStringPboardType, NSHTMLPboardType] 逐个 setString
        let _ = (text, html);
        anyhow::bail!("macOS write_clipboard_multi: pending real-device verification")
    }
}

#[cfg(target_os = "macos")]
pub use imp::write_clipboard_multi;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cf_html_envelope_offsets_consistent() {
        let cf = build_cf_html("<b>hi</b>");
        assert!(cf.starts_with("Version:0.9\r\n"));
        let parse = |key: &str| -> usize {
            let line = cf.lines().find(|l| l.starts_with(key)).unwrap();
            let digits = &line[key.len() + 1..];
            assert_eq!(digits.len(), 10, "{key} not 10 digits: {digits}");
            digits.parse().unwrap()
        };
        let start_html = parse("StartHTML");
        let end_html = parse("EndHTML");
        let start_frag = parse("StartFragment");
        let end_frag = parse("EndFragment");
        assert_eq!(&cf[start_frag..end_frag], "<b>hi</b>");
        assert_eq!(cf.len(), end_html);
        assert_eq!(&cf[start_html..start_html + 5], "<html");
    }
}
