use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            DispatchMessageW, GetMessageW, MSG, TranslateMessage, WM_HOTKEY,
        },
    },
    core::Error as WinError,
};

use super::{EXIT_HOTKEY_ID, OverlayError};

pub(super) fn run(window: HWND) -> Result<(), OverlayError> {
    let mut message = MSG::default();
    loop {
        // SAFETY: message is writable, and no HWND or message range limits the queue.
        match unsafe { GetMessageW(&mut message, None, 0, 0) }.0 {
            -1 => {
                return Err(OverlayError {
                    operation: "GetMessageW",
                    source: WinError::from_thread(),
                });
            }
            0 => return Ok(()),
            _ => {}
        }

        if message.hwnd == window
            && message.message == WM_HOTKEY
            && message.wParam.0 == EXIT_HOTKEY_ID as usize
        {
            return Ok(());
        }
        // SAFETY: GetMessageW filled message with a keyboard or window message for this thread.
        let _ = unsafe { TranslateMessage(&message) };
        // SAFETY: message came from this thread's queue and is still initialized.
        unsafe { DispatchMessageW(&message) };
    }
}
