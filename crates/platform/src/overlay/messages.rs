use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT},
        UI::WindowsAndMessaging::{
            DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
            PeekMessageW, QS_ALLINPUT, TranslateMessage, WM_HOTKEY, WM_QUIT,
        },
    },
    core::Error as WinError,
};

use super::{EXIT_HOTKEY_ID, OverlayError, SessionEnd};

const MAX_TIMEOUT_MILLISECONDS: u32 = u32::MAX - 1;

thread_local! {
    static MANUAL: Cell<bool> = const { Cell::new(false) };
    static DISPLAY_CHANGED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn display_changed() {
    let _ = DISPLAY_CHANGED.try_with(|flag| flag.set(true));
}

fn pending_change() -> Option<SessionEnd> {
    DISPLAY_CHANGED
        .replace(false)
        .then_some(SessionEnd::DisplaysChanged)
}

/// Dispatches messages on the overlay thread until timeout, shutdown or reconfiguration.
///
/// # Errors
/// Returns an overlay error when waiting for input fails.
pub fn wait(timeout: Duration) -> Result<Option<SessionEnd>, OverlayError> {
    let start = Instant::now();
    let mut message = MSG::default();
    loop {
        super::tray::poll();
        if super::tray::pending() {
            return Ok(pending_change());
        }
        // SAFETY: message is writable, and no HWND or message range limits the queue.
        if unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            if is_exit(&message) {
                return Ok(Some(SessionEnd::Exit));
            }
            dispatch(&message);
            if start.elapsed() >= timeout || super::panel::input::pending() {
                return Ok(pending_change());
            }
            continue;
        }

        let remaining = timeout.saturating_sub(start.elapsed());
        let milliseconds = u32::try_from(remaining.as_nanos().div_ceil(1_000_000))
            .unwrap_or(MAX_TIMEOUT_MILLISECONDS)
            .min(MAX_TIMEOUT_MILLISECONDS);
        if milliseconds == 0 {
            return Ok(pending_change());
        }
        // SAFETY: No handles are passed. Windows waits on the calling thread's message queue.
        match unsafe {
            MsgWaitForMultipleObjectsEx(None, milliseconds, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
        } {
            WAIT_OBJECT_0 | WAIT_TIMEOUT => {}
            _ => {
                return Err(OverlayError {
                    operation: "MsgWaitForMultipleObjectsEx",
                    source: WinError::from_thread(),
                });
            }
        }
    }
}

fn is_exit(message: &MSG) -> bool {
    message.message == WM_QUIT
        || (message.hwnd.is_invalid()
            && message.message == WM_HOTKEY
            && message.wParam.0 == EXIT_HOTKEY_ID as usize)
}

/// User pause state shared by all displays on the current thread.
#[must_use]
pub fn manually_paused() -> bool {
    MANUAL.get()
}

pub(super) fn toggle() {
    MANUAL.set(!MANUAL.get());
}

fn dispatch(message: &MSG) {
    if super::panel::input::translate(message) {
        return;
    }
    if message.hwnd.is_invalid()
        && message.message == WM_HOTKEY
        && matches!(
            i32::try_from(message.wParam.0),
            Ok(super::hotkeys::PAUSE_ID | super::hotkeys::OTHER_ID)
        )
    {
        toggle();
        return;
    }
    // SAFETY: PeekMessageW retrieved an initialized message from the calling thread's queue.
    let _ = unsafe { TranslateMessage(message) };
    // SAFETY: PeekMessageW retrieved an initialized message from the calling thread's queue.
    unsafe { DispatchMessageW(message) };
}

#[test]
fn repeated_display_notifications_request_one_rebuild() {
    display_changed();
    display_changed();
    assert_eq!(pending_change(), Some(SessionEnd::DisplaysChanged));
    assert_eq!(pending_change(), None);
}

#[test]
fn manual_pause_survives_automatic_resume_and_toggles_back() {
    use windows::Win32::Foundation::WPARAM;
    let key = MSG {
        message: WM_HOTKEY,
        wParam: WPARAM(super::hotkeys::PAUSE_ID as usize),
        ..Default::default()
    };
    assert!(!is_exit(&key));
    dispatch(&key);
    assert!(super::paused(false));
    super::power::notify(
        windows::Win32::UI::WindowsAndMessaging::WM_WTSSESSION_CHANGE,
        WPARAM(windows::Win32::UI::WindowsAndMessaging::WTS_SESSION_UNLOCK as usize),
        super::LPARAM(0),
    );
    assert!(super::paused(false));
    dispatch(&key);
    assert!(!super::paused(false));
}
