//! Windows glass helpers for the app windows.
//!
//! GPUI requests the OS blur through `WindowBackgroundAppearance::Blurred`,
//! but on some Windows setups that backdrop composites over an opaque black
//! surface. A window-level layered alpha is the fallback: the desktop (and
//! whatever window is behind) shows through every app window without changing
//! the per-pixel rendering. The alpha is deliberately high enough that the
//! light text and dark cards stay readable.

#[cfg(target_os = "windows")]
pub fn apply(window: &gpui_kit::Window) {
    use raw_window_handle::RawWindowHandle;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    use windows::core::BOOL;

    let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
    let dark_mode = BOOL(1);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_mode as *const _ as *const core::ffi::c_void,
            std::mem::size_of_val(&dark_mode) as u32,
        );

        use windows::Win32::Foundation::COLORREF;
        use windows::Win32::UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, SetLayeredWindowAttributes,
            SetWindowLongPtrW, WS_EX_LAYERED,
        };
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 190, LWA_ALPHA);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply(_window: &gpui_kit::Window) {}
