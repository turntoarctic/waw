pub struct SavedFocus(isize);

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

    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::Win32::System::Ole::CF_UNICODETEXT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow,
    };

    use super::build_cf_html;

    pub fn capture_focus() -> Option<super::SavedFocus> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() {
            return None;
        }
        // 从工具箱按钮打开面板时，前台窗口是本进程自己；此时只应写回剪贴板，
        // 不能再把 Ctrl+V 发回工具箱。只有外部应用才记录为自动粘贴目标。
        let mut process_id = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut process_id));
        }
        (process_id != std::process::id()).then_some(super::SavedFocus(hwnd.0 as isize))
    }

    pub fn restore_focus(f: super::SavedFocus) -> bool {
        let hwnd = HWND(f.0 as *mut _);
        // HWND 会被系统回收复用：过期句柄可能指向无关窗口，先验证再恢复
        unsafe { IsWindow(Some(hwnd)).as_bool() && SetForegroundWindow(hwnd).as_bool() }
    }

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
pub use imp::{capture_focus, restore_focus, write_clipboard_multi};

#[cfg(target_os = "macos")]
mod imp {
    // shortcut: mac 路径未经真机验证, 有 mac 机器时手动验证
    use super::SavedFocus;

    pub fn capture_focus() -> Option<SavedFocus> {
        todo!("NSWorkspace.sharedWorkspace().frontmostApplication 记录 bundleURL+pid")
    }

    pub fn restore_focus(_f: SavedFocus) -> bool {
        todo!("NSRunningApplication.activate(from options)")
    }

    pub fn write_clipboard_multi(text: Option<&str>, html: Option<&str>) -> anyhow::Result<()> {
        // NSPasteboard generalPasteboard: declareTypes [NSStringPboardType, NSHTMLPboardType] 逐个 setString
        let _ = (text, html);
        anyhow::bail!("macOS write_clipboard_multi: pending real-device verification")
    }
}

#[cfg(target_os = "macos")]
pub use imp::{capture_focus, restore_focus, write_clipboard_multi};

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
