use std::cell::Cell;
use std::time::{Duration, Instant};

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
    static DISPLAY_CHANGED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn display_changed() {
    let _ = DISPLAY_CHANGED.try_with(|flag| flag.set(true));
}

pub(super) fn reset_display_change() {
    DISPLAY_CHANGED.set(false);
}

/// Dispatches messages on the overlay thread until timeout, shutdown or reconfiguration.
pub fn wait(timeout: Duration) -> Result<Option<SessionEnd>, OverlayError> {
    let start = Instant::now();
    let mut message = MSG::default();
    loop {
        // SAFETY: message is writable, and no HWND or message range limits the queue.
        if unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            if is_exit(&message) {
                return Ok(Some(SessionEnd::Exit));
            }
            dispatch(&message);
            if start.elapsed() >= timeout {
                return Ok(DISPLAY_CHANGED.get().then_some(SessionEnd::DisplaysChanged));
            }
            continue;
        }

        let remaining = timeout.saturating_sub(start.elapsed());
        let milliseconds = remaining
            .as_nanos()
            .div_ceil(1_000_000)
            .min(MAX_TIMEOUT_MILLISECONDS.into()) as u32;
        if milliseconds == 0 {
            return Ok(DISPLAY_CHANGED.get().then_some(SessionEnd::DisplaysChanged));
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

fn dispatch(message: &MSG) {
    // SAFETY: PeekMessageW retrieved an initialized message from the calling thread's queue.
    let _ = unsafe { TranslateMessage(message) };
    // SAFETY: PeekMessageW retrieved an initialized message from the calling thread's queue.
    unsafe { DispatchMessageW(message) };
}
