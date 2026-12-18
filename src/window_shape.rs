//! Native rounded window regions for transparent, borderless GPUI windows.
//!
//! A rounded root view alone leaves the rectangular window background visible
//! in the corners. Clipping the HWND with the matching rounded region removes
//! that leftover corner area on Windows.

#[cfg(target_os = "windows")]
pub fn apply_rounded(window: &gpui_kit::Window, radius: f32) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, CreateRoundRectRgn, DeleteObject, HGDIOBJ, SetWindowRgn,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect};

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
    let diameter = (radius * window.scale_factor() * 2.).round().max(2.) as i32;
    // The first SetWindowRgn call can make Windows add an invisible non-client
    // border around the original client rect. Re-read the geometry and clip to
    // the client rect itself so the native region and the rounded root view
    // coincide (no white ring between the two rounded contours).
    for _ in 0..2 {
        let mut rect = RECT::default();
        let mut client = RECT::default();
        let mut origin = POINT::default();
        unsafe {
            if GetWindowRect(hwnd, &mut rect).is_err()
                || GetClientRect(hwnd, &mut client).is_err()
                || !ClientToScreen(hwnd, &mut origin).as_bool()
            {
                return;
            }
        }
        let width = client.right - client.left;
        let height = client.bottom - client.top;
        if width <= 0 || height <= 0 {
            return;
        }
        let left = origin.x - rect.left;
        let top = origin.y - rect.top;
        unsafe {
            let region = CreateRoundRectRgn(
                left,
                top,
                left + width + 1,
                top + height + 1,
                diameter,
                diameter,
            );
            if region.0.is_null() {
                return;
            }
            if SetWindowRgn(hwnd, Some(region), true) == 0 {
                let _ = DeleteObject(HGDIOBJ(region.0));
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn apply_rounded(_window: &gpui_kit::Window, _radius: f32) {}
