use std::mem::size_of;

use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
    UI::WindowsAndMessaging::{GetDesktopWindow, GetShellWindow, IsIconic, IsWindowVisible},
};

pub(super) fn visible_bounds(window: HWND) -> Option<RECT> {
    // SAFETY: These queries inspect handles without retaining them.
    if unsafe {
        window.is_invalid()
            || window == GetDesktopWindow()
            || window == GetShellWindow()
            || !IsWindowVisible(window).as_bool()
            || IsIconic(window).as_bool()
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
            size_of::<u32>() as u32,
        )
        .ok()?;
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut bounds as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
        .ok()?;
    }
    (cloaked == 0).then_some(bounds)
}
