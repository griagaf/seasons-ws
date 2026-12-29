//! Translate native dialog navigation before dispatching ordinary messages.
use super::{Cell, DISMISS, HWND};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN},
    WindowsAndMessaging::{
        IsChild, IsDialogMessageW, MSG, WM_COMMAND, WM_DPICHANGED, WM_HSCROLL, WM_KEYDOWN,
    },
};

thread_local! {
    pub(super) static ROOT: Cell<HWND> = Cell::default();
    pub(super) static INPUT: Cell<Option<usize>> = const { Cell::new(None) };
    pub(super) static SLIDE: Cell<usize> = Cell::default();
}

pub(super) fn receive(message: u32, id: usize, data: isize) {
    match message {
        WM_COMMAND if id < 65536 && data != 0 => INPUT.set(Some(id)),
        WM_HSCROLL => SLIDE.set(data.cast_unsigned()),
        WM_DPICHANGED => DISMISS.set(true),
        _ => {}
    }
}

pub(in crate::overlay) fn translate(message: &MSG) -> bool {
    let root = ROOT.get();
    if root.is_invalid()
        // SAFETY: IsChild only compares opaque handles.
        || !(message.hwnd == root || unsafe { IsChild(root, message.hwnd) }.as_bool())
    {
        return false;
    }
    if message.message == WM_KEYDOWN {
        if message.wParam.0 == usize::from(VK_ESCAPE.0) {
            DISMISS.set(true);
            return true;
        }
        if message.wParam.0 == usize::from(VK_RETURN.0) {
            return false;
        }
    }
    // SAFETY: The live popup and message belong to this message pump.
    unsafe { IsDialogMessageW(root, &raw const *message).as_bool() }
}

pub(in crate::overlay) fn pending() -> bool {
    !ROOT.get().is_invalid() && (DISMISS.get() || INPUT.get().is_some() || SLIDE.get() != 0)
}
