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
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardOwner, OpenClipboard, RegisterClipboardFormatW,
        SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::Win32::System::Ole::CF_UNICODETEXT;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    use windows::core::PWSTR;

    fn friendly_source_name(stem: &str) -> String {
        match stem.to_ascii_lowercase().as_str() {
            "msedge" => "Microsoft Edge".to_string(),
            "chrome" => "Chrome".to_string(),
            "firefox" => "Firefox".to_string(),
            "code" => "VS Code".to_string(),
            "devenv" => "Visual Studio".to_string(),
            "wechat" | "weixin" => "微信".to_string(),
            "qq" => "QQ".to_string(),
            "notepad" => "记事本".to_string(),
            "notepad++" => "Notepad++".to_string(),
            "winword" => "Word".to_string(),
            "excel" => "Excel".to_string(),
            "powerpnt" => "PowerPoint".to_string(),
            "explorer" => "文件资源管理器".to_string(),
            "cmd" => "命令提示符".to_string(),
            "windowsterminal" => "Windows Terminal".to_string(),
            "powershell" | "pwsh" => "PowerShell".to_string(),
            _ => stem.to_string(),
        }
    }

    /// 尽可能识别当前剪贴板的来源应用。
    ///
    /// Windows 剪贴板不会持久保存来源信息：优先读取剪贴板所有者窗口
    /// （OpenClipboard 传入的 hWnd），没有所有者时退回当前前台窗口。
    /// 返回可执行文件名（常见应用转成友好名称）；如果无法访问该进程，
    /// 或只是本程序自己刚写回的内容，则返回 None。
    pub fn clipboard_source_app() -> Option<String> {
        unsafe {
            let owner = GetClipboardOwner().ok();
            let hwnd = match owner {
                Some(hwnd) if !hwnd.0.is_null() => hwnd,
                _ => GetForegroundWindow(),
            };
            if hwnd.0.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(HWND(hwnd.0), Some(&mut pid));
            if pid == 0 || pid == std::process::id() {
                return None;
            }
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 1024];
            let mut length = buffer.len() as u32;
            let result = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_FORMAT(0),
                PWSTR(buffer.as_mut_ptr()),
                &mut length,
            );
            let _ = CloseHandle(process);
            result.ok()?;
            let path = String::from_utf16_lossy(&buffer[..length as usize]);
            let stem = std::path::Path::new(&path).file_stem()?.to_str()?;
            (!stem.is_empty()).then(|| friendly_source_name(stem))
        }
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
pub use imp::{clipboard_source_app, write_clipboard_multi};

#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::{NSRunningApplication, NSWorkspace};

    /// macOS 没有类似 Windows `GetClipboardOwner` 的稳定写入者窗口 API，
    /// 因此用 NSPasteboard 变化被捕获时的最前台应用作为来源。
    /// 返回的是 `NSRunningApplication.localizedName`（系统本地化名称）。
    pub fn clipboard_source_app() -> Option<String> {
        let workspace = NSWorkspace::sharedWorkspace();
        let app = workspace.frontmostApplication()?;
        if app == NSRunningApplication::currentApplication() {
            return None;
        }
        let name = app
            .localizedName()
            .map(|name| name.to_string())
            .filter(|name| !name.trim().is_empty())
            .or_else(|| app.bundleIdentifier().map(|id| id.to_string()))?;
        let name = name.trim();
        (!name.is_empty()).then(|| name.to_string())
    }

    pub fn write_clipboard_multi(text: Option<&str>, html: Option<&str>) -> anyhow::Result<()> {
        let mut clipboard = arboard::Clipboard::new()?;
        if let Some(html) = html {
            clipboard.set_html(html.to_owned(), text.map(str::to_owned))?;
        } else if let Some(text) = text {
            clipboard.set_text(text.to_owned())?;
        } else {
            anyhow::bail!("该记录没有可写入的文本内容");
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
pub use imp::{clipboard_source_app, write_clipboard_multi};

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
