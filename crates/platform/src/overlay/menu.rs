//! Notification icon bounds for flyout placement.
use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect},
};
pub(super) fn anchor(hwnd: HWND) -> RECT {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: u32::try_from(size_of::<NOTIFYICONIDENTIFIER>()).unwrap_or_default(),
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    // SAFETY: The identifier is sized and refers to our live tray host.
    if let Ok(rect) = unsafe { Shell_NotifyIconGetRect(&raw const id) } {
        return rect;
    }
    let [x, y] = super::cursor_position().unwrap_or_default();
    RECT {
        left: x,
        top: y,
        right: x,
        bottom: y,
    }
}
