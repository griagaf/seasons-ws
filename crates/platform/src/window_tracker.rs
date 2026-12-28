use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{E_FAIL, HWND},
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook},
            WindowsAndMessaging::{
                EVENT_OBJECT_CLOAKED, EVENT_OBJECT_CREATE, EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_REORDER, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, OBJID_WINDOW,
                WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
            },
        },
    },
    core::{Error as WinError, Owned},
};

use crate::{Overlay, OverlayError, WindowBounds, window_snapshot::WindowScan};

const SCAN_INTERVAL: Duration = Duration::from_secs(1);

thread_local! {
    static DIRTY: Cell<bool> = const { Cell::new(false) };
}

/// Caches window bounds on the overlay thread.
pub struct WindowTracker<'a> {
    overlays: &'a [Overlay<'a>],
    _hooks: [Owned<HWINEVENTHOOK>; 5],
    scan: WindowScan,
    current: Vec<WindowBounds>,

    next_scan: Instant,
    initialized: bool,
}

impl<'a> WindowTracker<'a> {
    /// Creates the initial snapshot tracker on the overlay thread.
    ///
    /// # Errors
    /// Returns the native hook registration failure if observation cannot start.
    pub fn new(overlays: &'a [Overlay<'a>]) -> Result<Self, OverlayError> {
        Ok(Self {
            overlays,
            _hooks: [
                install_hook(EVENT_OBJECT_CREATE, EVENT_OBJECT_REORDER)?,
                install_hook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE)?,
                install_hook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED)?,
                install_hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND)?,
                install_hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND)?,
            ],
            scan: WindowScan::default(),
            current: Vec::new(),

            next_scan: Instant::now(),
            initialized: false,
        })
    }

    /// Returns the initial or changed snapshot. An interrupted scan keeps the previous one.
    ///
    /// # Errors
    /// Returns a window enumeration failure while retaining the last good snapshot.
    pub fn refresh(&mut self) -> Result<Option<&[WindowBounds]>, OverlayError> {
        let now = Instant::now();
        if !DIRTY.with(|dirty| dirty.replace(false)) && now < self.next_scan {
            return Ok(None);
        }
        if !self
            .scan
            .collect(self.overlays)
            .map_err(|source| OverlayError {
                operation: "EnumWindows",
                source,
            })?
        {
            self.next_scan = now + SCAN_INTERVAL;
            return Ok(None);
        }
        let initial = !self.initialized;
        self.initialized = true;
        self.next_scan = now + SCAN_INTERVAL;
        if !initial && self.current == self.scan.pending() {
            return Ok(None);
        }
        self.current = self.scan.publish(std::mem::take(&mut self.current));
        Ok(Some(&self.current))
    }
}

fn install_hook(first: u32, last: u32) -> Result<Owned<HWINEVENTHOOK>, OverlayError> {
    // SAFETY: The static callback is delivered only on the installing overlay thread.
    let hook = unsafe {
        SetWinEventHook(
            first,
            last,
            None,
            Some(window_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    if hook.is_invalid() {
        return Err(OverlayError {
            operation: "SetWinEventHook",
            source: WinError::from_hresult(E_FAIL),
        });
    }
    // SAFETY: A successful registration is uniquely owned and dropped on this thread.
    Ok(unsafe { Owned::new(hook) })
}

unsafe extern "system" fn window_event(
    _: HWINEVENTHOOK,
    event: u32,
    _: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if affects_snapshot(event, object, child) {
        let _ = DIRTY.try_with(|dirty| dirty.set(true));
    }
}

fn affects_snapshot(event: u32, object: i32, child: i32) -> bool {
    matches!(
        event,
        EVENT_SYSTEM_FOREGROUND | EVENT_SYSTEM_MINIMIZESTART | EVENT_SYSTEM_MINIMIZEEND
    ) || (object == OBJID_WINDOW.0 && child == 0)
}

#[cfg(test)]
mod event_tests;
