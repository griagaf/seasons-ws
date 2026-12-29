//! One service window per interactive session, independent of display rebuilds.
use super::{OverlayError, WINDOW_CLASS, Window, WindowClass};
use std::{thread, time::Duration};
use windows::{
    Win32::{
        Foundation::{E_FAIL, ERROR_ALREADY_EXISTS, GetLastError, HANDLE},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, CreateWindowExW, FindWindowW, GetWindowThreadProcessId,
            PostMessageW, WM_APP, WS_EX_TOOLWINDOW, WS_POPUP,
        },
    },
    core::{Owned, w},
};
const TITLE: windows::core::PCWSTR = w!("Seasons.Services");
pub(super) const OPEN: u32 = WM_APP + 1;
/// Keeps the session name alive until preferences have been flushed.
pub struct Instance {
    _guard: Owned<HANDLE>,
}
impl Instance {
    /// Signals the existing host and returns None for a secondary launch.
    ///
    /// # Errors
    /// Returns a native error if ownership or delivery cannot be established.
    pub fn acquire() -> Result<Option<Self>, OverlayError> {
        // SAFETY: The name is static. No ownership of the mutex is requested.
        let handle = unsafe { CreateMutexW(None, false, w!(r"Local\Seasons.Services.1")) }
            .map_err(|source| OverlayError {
                operation: "CreateMutexW",
                source,
            })?;
        // SAFETY: Read immediately after creating the handle on this thread.
        let existing = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        // SAFETY: CreateMutexW returned a fresh handle even when opening an existing mutex.
        let guard = unsafe { Owned::new(handle) };
        if !existing {
            return Ok(Some(Self { _guard: guard }));
        }
        signal().map_err(|source| OverlayError {
            operation: "Open Seasons",
            source,
        })?;
        Ok(None)
    }
}
fn signal() -> windows::core::Result<()> {
    for _ in 0..60 {
        // SAFETY: Both filters are static. Only a value message crosses processes.
        if let Ok(hwnd) = unsafe { FindWindowW(WINDOW_CLASS, TITLE) } {
            let mut process = 0;
            // SAFETY: The PID output is local and we only grant activation to the live host.
            unsafe {
                GetWindowThreadProcessId(hwnd, Some(&raw mut process));
                if process != 0 {
                    let _ = AllowSetForegroundWindow(process);
                }
            }
            // SAFETY: The borrowed window receives no pointers or owned handles.
            return unsafe { PostMessageW(Some(hwnd), OPEN, super::WPARAM(0), super::LPARAM(0)) };
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(windows::core::Error::from_hresult(E_FAIL))
}
pub(super) fn host(class: &WindowClass) -> Result<Window, OverlayError> {
    // SAFETY: The registered class outlives this hidden top-level broadcast receiver.
    unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            WINDOW_CLASS,
            TITLE,
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(class.0),
            None,
        )
    }
    .map(Window)
    .map_err(|source| OverlayError {
        operation: "CreateWindowExW (services)",
        source,
    })
}
