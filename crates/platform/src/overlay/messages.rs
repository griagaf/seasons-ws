use std::time::{Duration, Instant};

use windows::{
    Win32::{
        Foundation::{HWND, WAIT_OBJECT_0, WAIT_TIMEOUT},
        UI::WindowsAndMessaging::{
            DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE,
            PeekMessageW, QS_ALLINPUT, TranslateMessage, WM_HOTKEY, WM_QUIT,
        },
    },
    core::Error as WinError,
};

use super::{EXIT_HOTKEY_ID, OverlayError};

const INFINITE: u32 = u32::MAX;

pub(super) fn run(window: HWND) -> Result<(), OverlayError> {
    wait(window, None).map(|_| ())
}

pub(super) fn wait(window: HWND, timeout: Option<Duration>) -> Result<bool, OverlayError> {
    let start = Instant::now();
    let mut message = MSG::default();
    loop {
        // SAFETY: message is writable, and no HWND or message range limits the queue.
        if unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            if is_exit(&message, window) {
                return Ok(false);
            }
            dispatch(&message);
            if timeout.is_some_and(|duration| start.elapsed() >= duration) {
                return Ok(true);
            }
            continue;
        }

        let milliseconds = timeout.map_or(INFINITE, |duration| {
            let remaining = duration.saturating_sub(start.elapsed());
            remaining
                .as_nanos()
                .div_ceil(1_000_000)
                .min((INFINITE - 1).into()) as u32
        });
        if milliseconds == 0 {
            return Ok(true);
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

fn is_exit(message: &MSG, window: HWND) -> bool {
    message.message == WM_QUIT
        || (message.hwnd == window
            && message.message == WM_HOTKEY
            && message.wParam.0 == EXIT_HOTKEY_ID as usize)
}

fn dispatch(message: &MSG) {
    // SAFETY: PeekMessageW retrieved an initialized message from the calling thread's queue.
    let _ = unsafe { TranslateMessage(message) };
    // SAFETY: PeekMessageW retrieved an initialized message from the calling thread's queue.
    unsafe { DispatchMessageW(message) };
}
