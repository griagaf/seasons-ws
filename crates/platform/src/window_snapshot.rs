use std::collections::HashSet;

use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT},
        UI::WindowsAndMessaging::{EnumWindows, GW_HWNDNEXT, GetTopWindow, GetWindow},
    },
    core::{BOOL, Result},
};

use crate::{Overlay, window_visibility};

#[cfg(test)]
mod tests;

/// Window bounds in physical pixels on the virtual desktop.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowBounds {
    pub(crate) id: usize,
    pub(crate) corner: i32,
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

impl WindowBounds {
    /// Opaque identifier stable across snapshots of a live window.
    #[must_use]
    pub fn id(self) -> usize {
        self.id
    }
    /// Physical inset at either end of the upper edge in pixels.
    #[must_use]
    pub fn corner(self) -> i32 {
        self.corner
    }
    /// Half-open rectangle in physical pixels, ordered left, top, right, bottom.
    #[must_use]
    pub fn rect(self) -> [i32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }
}

#[derive(Default)]
pub(crate) struct WindowScan {
    candidates: HashSet<usize>,
    pending: Vec<WindowBounds>,
}

impl WindowScan {
    /// Borrows the last complete scan until the next collection.
    pub(crate) fn pending(&self) -> &[WindowBounds] {
        &self.pending
    }

    /// Takes the new snapshot and keeps the previous storage for the next scan.
    pub(crate) fn publish(&mut self, old: Vec<WindowBounds>) -> Vec<WindowBounds> {
        std::mem::replace(&mut self.pending, old)
    }

    pub(crate) fn collect(&mut self, overlays: &[Overlay<'_>]) -> Result<bool> {
        self.candidates.clear();
        // SAFETY: EnumWindows runs the callback synchronously and never retains the set pointer.
        unsafe {
            EnumWindows(
                Some(remember_window),
                LPARAM(&mut self.candidates as *mut _ as isize),
            )?;
        }
        self.pending.clear();
        // SAFETY: Null requests the first top-level window and needs no live handle.
        let mut next = unsafe { GetTopWindow(None) }.ok();
        // The limit also covers windows inserted after EnumWindows and breaks Z-order cycles.
        let limit = self.candidates.len().saturating_mul(2).saturating_add(32);
        for _ in 0..limit {
            if self.candidates.is_empty() {
                return Ok(true);
            }
            let Some(window) = next else {
                break;
            };
            if self.candidates.remove(&(window.0.addr()))
                && let Some(bounds) = visible_window(window, overlays)
            {
                self.pending.push(bounds);
            }
            // SAFETY: GetWindow only queries the handle and reports a vanished window as failure.
            next = unsafe { GetWindow(window, GW_HWNDNEXT) }.ok();
        }
        self.pending.clear();
        Ok(false)
    }
}

fn visible_window(window: HWND, overlays: &[Overlay<'_>]) -> Option<WindowBounds> {
    if overlays.iter().any(|overlay| overlay.hwnd() == window) {
        return None;
    }
    let bounds = window_visibility::visible_bounds(window)?;
    Some(WindowBounds {
        id: window.0.addr(),
        corner: window_visibility::corner_inset(window),
        left: bounds.left,
        top: bounds.top,
        right: bounds.right,
        bottom: bounds.bottom,
    })
}

unsafe extern "system" fn remember_window(window: HWND, context: LPARAM) -> BOOL {
    // SAFETY: WindowScan passes a live exclusive set pointer for this synchronous invocation.
    let candidates = unsafe { &mut *(context.0 as *mut HashSet<usize>) };
    candidates.insert(window.0.addr());
    true.into()
}

pub(crate) fn relative_bounds(bounds: WindowBounds, monitor: RECT) -> Option<WindowBounds> {
    if bounds.left.max(monitor.left) >= bounds.right.min(monitor.right)
        || bounds.top.max(monitor.top) >= bounds.bottom.min(monitor.bottom)
    {
        return None;
    }
    Some(WindowBounds {
        id: bounds.id,
        corner: bounds.corner,
        left: bounds.left.saturating_sub(monitor.left),
        top: bounds.top.saturating_sub(monitor.top),
        right: bounds.right.saturating_sub(monitor.left),
        bottom: bounds.bottom.saturating_sub(monitor.top),
    })
}
