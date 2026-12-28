//! Thread-owned global shortcuts.
use super::{EXIT_HOTKEY_ID, OverlayError};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey, VK_F10,
};
pub(super) struct ExitHotkey;

impl ExitHotkey {
    pub(super) fn register() -> Result<Self, OverlayError> {
        // SAFETY: The hotkey targets this thread and the ID is in the application range.
        unsafe {
            RegisterHotKey(
                None,
                EXIT_HOTKEY_ID,
                MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                u32::from(VK_F10.0),
            )
        }
        .map_err(|source| OverlayError {
            operation: "RegisterHotKey (Ctrl+Alt+Shift+F10)",
            source,
        })?;
        Ok(Self)
    }
}

impl Drop for ExitHotkey {
    fn drop(&mut self) {
        // SAFETY: Registration succeeded, and the registering thread is still live.
        let _ = unsafe { UnregisterHotKey(None, EXIT_HOTKEY_ID) };
    }
}
