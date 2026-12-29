//! Translate native dialog navigation before dispatching ordinary messages.
use super::{Cell, DISMISS, HWND};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN},
    WindowsAndMessaging::{
        IsChild, IsDialogMessageW, MSG, WM_COMMAND, WM_DPICHANGED, WM_HSCROLL, WM_KEYDOWN,
        WM_SYSKEYDOWN,
    },
};

thread_local! {
    pub(super) static RECORD:Cell<bool>=const{Cell::new(false)};
    pub(super) static KEY:Cell<Option<String>>=const{Cell::new(None)};
    pub(super) static ROOT: Cell<HWND> = Cell::default();
    pub(super) static INPUT: Cell<Option<(usize,usize)>> = const { Cell::new(None) };
    pub(super) static SLIDE: Cell<usize> = Cell::default();
}

pub(super) fn receive(message: u32, id: usize, data: isize) {
    match message {
        WM_COMMAND if (1..=usize::from(u16::MAX)).contains(&id) && data != 0 => {
            INPUT.set(Some((id, data.cast_unsigned())));
        }
        WM_HSCROLL => SLIDE.set(data.cast_unsigned()),
        WM_DPICHANGED | windows::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE => {
            DISMISS.set(true);
        }
        _ => {}
    }
}

pub(in crate::overlay) fn translate(message: &MSG) -> bool {
    const PRIOR_DOWN: isize = 1 << 30;
    let root = ROOT.get();
    if root.is_invalid()
        // SAFETY: IsChild only compares opaque handles.
        || !(message.hwnd == root || unsafe { IsChild(root, message.hwnd) }.as_bool())
    {
        return false;
    }
    if matches!(message.message, WM_KEYDOWN | WM_SYSKEYDOWN) {
        if message.lParam.0 & PRIOR_DOWN != 0 && message.wParam.0 == usize::from(VK_RETURN.0) {
            return true;
        }
        if message.wParam.0 == usize::from(VK_ESCAPE.0) {
            DISMISS.set(true);
            return true;
        }
        if RECORD.get()
            && let Some(chord) = chord(message.wParam.0)
        {
            KEY.set(Some(chord));
            RECORD.set(false);
            return true;
        }
        if message.wParam.0 == usize::from(VK_RETURN.0) {
            return activate(message.hwnd);
        }
    }
    // SAFETY: The live popup and message belong to this message pump.
    unsafe { IsDialogMessageW(root, &raw const *message).as_bool() }
}

pub(in crate::overlay) fn pending() -> bool {
    !ROOT.get().is_invalid()
        && (DISMISS.get()
            || INPUT.get().is_some()
            || SLIDE.get() != 0
            || KEY.with(|key| {
                let v = key.take();
                let pending = v.is_some();
                key.set(v);
                pending
            }))
}

fn chord(code: usize) -> Option<String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_F1, VK_F24};
    let vk = u16::try_from(code).ok()?;
    let letter = u8::try_from(vk)
        .ok()
        .filter(|v| v.is_ascii_uppercase() || v.is_ascii_digit());
    let key = if let Some(ch) = letter {
        char::from(ch).to_string()
    } else if (VK_F1.0..=VK_F24.0).contains(&vk) {
        format!("F{}", vk - VK_F1.0 + 1)
    } else {
        return None;
    };
    modifiers(&key)
}

fn modifiers(key: &str) -> Option<String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
    };
    let mut parts = Vec::new();
    for (modifier, label) in [(VK_CONTROL, "Ctrl"), (VK_MENU, "Alt"), (VK_SHIFT, "Shift")] {
        // SAFETY: Samples a fixed virtual modifier in this window's message queue.
        if unsafe { GetKeyState(i32::from(modifier.0)) } < 0 {
            parts.push(label);
        }
    }
    // SAFETY: Both keys are fixed virtual modifiers in the current thread queue.
    if unsafe { GetKeyState(i32::from(VK_LWIN.0)) | GetKeyState(i32::from(VK_RWIN.0)) } < 0 {
        parts.push("Win");
    }
    if parts.is_empty() {
        return None;
    }
    parts.push(key);
    Some(parts.join("+"))
}

fn activate(child: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{BM_CLICK, GetClassNameW, SendMessageW};
    let mut name = [0u16; 16];
    // SAFETY: The destination is bounded and activation carries no pointers.
    unsafe {
        let count = GetClassNameW(child, &mut name);
        if count == 6 && String::from_utf16_lossy(&name[..6]).eq_ignore_ascii_case("button") {
            SendMessageW(child, BM_CLICK, None, None);
            return true;
        }
    }
    false
}

pub(in crate::overlay) fn visible() -> bool {
    !ROOT.get().is_invalid()
}
