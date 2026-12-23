use std::mem::size_of;

use crate::window_snapshot;

use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
    UI::WindowsAndMessaging::{
        GetDesktopWindow, GetForegroundWindow, GetShellWindow, IsIconic, IsWindowVisible,
    },
};

/// Identifies the observed window while it exists. Windows can reuse handles.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActiveWindowId(usize);

/// A horizontal edge in physical pixels relative to the overlay origin.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActiveEdge {
    pub window: ActiveWindowId,
    pub x_start: i32,
    /// Exclusive end of the edge.
    pub x_end: i32,
    pub y: i32,
}

pub(crate) fn edge(overlay: HWND, monitor: RECT) -> Option<ActiveEdge> {
    // SAFETY: These queries return handles without retaining them.
    let window = unsafe { GetForegroundWindow() };
    if window == overlay {
        return None;
    }
    let [x_start, x_end, y] = clip_top(visible_bounds(window)?, monitor)?;
    // SAFETY: Re-read activation after the DWM queries.
    if unsafe { GetForegroundWindow() } != window {
        return None;
    }
    Some(ActiveEdge {
        window: ActiveWindowId(window.0 as usize),
        x_start,
        x_end,
        y,
    })
}

pub(crate) fn visible_bounds(window: HWND) -> Option<RECT> {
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

#[cfg(test)]
mod tests;

fn clip_top(window: RECT, monitor: RECT) -> Option<[i32; 3]> {
    let bounds = window_snapshot::relative_bounds(HWND::default(), window, monitor)?;
    let height = monitor.bottom.checked_sub(monitor.top)?;
    if !(0..height).contains(&bounds.top) {
        return None;
    }
    Some([
        bounds.left.max(0),
        bounds.right.min(monitor.right.checked_sub(monitor.left)?),
        bounds.top,
    ])
}
