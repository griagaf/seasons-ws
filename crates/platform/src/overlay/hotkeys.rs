//! Thread-owned global shortcuts.
use super::{EXIT_HOTKEY_ID, OverlayError};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey, VK_F1, VK_F10,
};
pub(super) struct Hotkey(i32);

thread_local! {
    static PAUSE: std::cell::Cell<Option<Hotkey>> = const { std::cell::Cell::new(None) };
}

/// Replaces the thread pause shortcut while retaining the old binding on conflict.
///
/// # Errors
/// Returns the registration failure if another application owns this shortcut.
pub fn replace_pause(value: &str) -> Result<(), OverlayError> {
    let id = PAUSE.with(|slot| {
        let old = slot.take();
        let alternate = matches!(old, Some(Hotkey(PAUSE_ID)));
        slot.set(old);
        if alternate { OTHER_ID } else { PAUSE_ID }
    });
    let candidate = Hotkey::pause(value, id)?;
    PAUSE.set(candidate);
    Ok(())
}

pub(super) struct Registration;

impl Registration {
    pub(super) fn start(value: &str) -> Self {
        if let Err(error) = replace_pause(value) {
            crate::show_error(&error.to_string());
        }
        Self
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        PAUSE.set(None);
    }
}

pub(super) const PAUSE_ID: i32 = 2;
pub(super) const OTHER_ID: i32 = 3;

fn shortcut(value: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut parts = value.rsplit('+');
    let key = match parts.next()?.as_bytes() {
        [byte @ (b'A'..=b'Z' | b'0'..=b'9')] => u32::from(*byte),
        [b'F', digits @ ..] => {
            let n = std::str::from_utf8(digits).ok()?.parse::<u32>().ok()?;
            if !(1..=24).contains(&n) {
                return None;
            }
            u32::from(VK_F1.0) + n - 1
        }
        _ => return None,
    };
    let mut flags = MOD_NOREPEAT;
    for part in parts {
        flags |= match part {
            "Ctrl" => MOD_CONTROL,
            "Alt" => MOD_ALT,
            "Shift" => MOD_SHIFT,
            "Win" => MOD_WIN,
            _ => return None,
        };
    }
    (flags != MOD_NOREPEAT).then_some((flags, key))
}

impl Hotkey {
    pub(super) fn pause(value: &str, id: i32) -> Result<Option<Self>, OverlayError> {
        let Some((flags, key)) = shortcut(value) else {
            return Ok(None);
        };
        // SAFETY: Registration and teardown run on the message pump thread.
        unsafe { RegisterHotKey(None, id, flags, key) }.map_err(|source| OverlayError {
            operation: "RegisterHotKey (pause)",
            source,
        })?;
        Ok(Some(Self(id)))
    }

    pub(super) fn exit() -> Result<Self, OverlayError> {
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
        Ok(Self(EXIT_HOTKEY_ID))
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        // SAFETY: Registration succeeded, and the registering thread is still live.
        let _ = unsafe { UnregisterHotKey(None, self.0) };
    }
}

#[test]
fn shortcuts_preserve_virtual_keys_and_suppress_repeat() {
    assert_eq!(
        shortcut("Ctrl+F1"),
        Some((MOD_CONTROL | MOD_NOREPEAT, u32::from(VK_F1.0)))
    );
    assert_eq!(
        shortcut("Alt+Shift+F24"),
        Some((MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, u32::from(VK_F1.0) + 23))
    );
    assert_eq!(
        shortcut("Win+0"),
        Some((MOD_WIN | MOD_NOREPEAT, u32::from(b'0')))
    );
    for invalid in ["", "A", "Cmd+F3", "Ctrl+F0", "Shift+F25"] {
        assert_eq!(shortcut(invalid), None, "{invalid}");
    }
}
