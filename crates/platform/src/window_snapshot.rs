use windows::Win32::Foundation::{HWND, RECT};

#[cfg(test)]
mod tests;

/// Window bounds in physical pixels relative to the overlay origin.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowBounds {
    pub id: usize,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub(crate) fn relative_bounds(window: HWND, bounds: RECT, monitor: RECT) -> Option<WindowBounds> {
    if bounds.left.max(monitor.left) >= bounds.right.min(monitor.right)
        || bounds.top.max(monitor.top) >= bounds.bottom.min(monitor.bottom)
    {
        return None;
    }
    Some(WindowBounds {
        id: window.0 as usize,
        left: bounds.left.saturating_sub(monitor.left),
        top: bounds.top.saturating_sub(monitor.top),
        right: bounds.right.saturating_sub(monitor.left),
        bottom: bounds.bottom.saturating_sub(monitor.top),
    })
}
