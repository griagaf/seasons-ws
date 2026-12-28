use std::mem::size_of;

use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Dwm::{
        DWM_WINDOW_CORNER_PREFERENCE, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
        DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DEFAULT, DWMWCP_ROUND, DWMWCP_ROUNDSMALL,
        DwmGetWindowAttribute,
    },
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{
            GWL_EXSTYLE, GWL_STYLE, GetDesktopWindow, GetShellWindow, GetWindowLongW, IsIconic,
            IsWindowVisible, IsZoomed, WS_CAPTION, WS_EX_LAYERED, WS_EX_TRANSPARENT,
        },
    },
};

pub(super) fn corner_inset(window: HWND) -> i32 {
    // SAFETY: IsZoomed only queries the supplied top-level handle.
    if unsafe { IsZoomed(window) }.as_bool() {
        return 0;
    }
    let mut preference = DWM_WINDOW_CORNER_PREFERENCE::default();
    // SAFETY: DWM receives a writable corner preference of the requested size.
    let result = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&mut preference as *mut DWM_WINDOW_CORNER_PREFERENCE).cast(),
            u32::try_from(size_of::<DWM_WINDOW_CORNER_PREFERENCE>()).unwrap_or_default(),
        )
    };
    if result.is_err() {
        return 0;
    }
    // SAFETY: Both queries read HWND metadata. Zero style on failure also means no caption.
    let (style, dpi) = unsafe {
        (
            GetWindowLongW(window, GWL_STYLE).cast_unsigned(),
            GetDpiForWindow(window),
        )
    };
    let radius = match preference {
        DWMWCP_ROUNDSMALL => 4,
        DWMWCP_ROUND => 8,
        DWMWCP_DEFAULT if style & WS_CAPTION.0 == WS_CAPTION.0 => 8,
        _ => return 0,
    };
    let dpi = if dpi == 0 { 96 } else { dpi };
    i32::try_from((radius * dpi + 48) / 96).unwrap_or(i32::MAX)
}

fn is_click_through_overlay(style: u32) -> bool {
    let mask = WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
    style & mask == mask
}

pub(super) fn visible_bounds(window: HWND) -> Option<RECT> {
    // SAFETY: These queries inspect handles without retaining them.
    if unsafe {
        window.is_invalid()
            || window == GetDesktopWindow()
            || window == GetShellWindow()
            || !IsWindowVisible(window).as_bool()
            || IsIconic(window).as_bool()
            || is_click_through_overlay(GetWindowLongW(window, GWL_EXSTYLE).cast_unsigned())
    } {
        return None;
    }
    let mut cloaked = 0u32;
    let mut bounds = RECT::default();
    // SAFETY: Each output points to a writable value of the type and size required by DWM.
    unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            u32::try_from(size_of::<u32>()).ok()?,
        )
        .ok()?;
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut bounds as *mut RECT).cast(),
            u32::try_from(size_of::<RECT>()).ok()?,
        )
        .ok()?;
    }
    (cloaked == 0).then_some(bounds)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::WS_EX_TOPMOST;

    #[test]
    fn cursor_overlays_do_not_cover_window_edges() {
        let overlay = WS_EX_TOPMOST.0 | WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0;
        assert!(is_click_through_overlay(overlay));
        assert!(!is_click_through_overlay(WS_EX_LAYERED.0));
        assert!(!is_click_through_overlay(WS_EX_TRANSPARENT.0));
        assert!(!is_click_through_overlay(0));
    }
}
