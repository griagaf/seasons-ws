//! DPI-specific text resources owned until after all child HWNDs are gone.
use super::HWND;
use windows::{
    Win32::{
        Foundation::WPARAM,
        Graphics::Gdi::{
            CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, DeleteObject,
            HFONT, OUT_DEFAULT_PRECIS,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{SendMessageW, WM_SETFONT},
        },
    },
    core::w,
};

pub(super) struct Type([HFONT; 2]);

impl Type {
    pub(super) fn new(parent: HWND) -> Self {
        // SAFETY: Parent is live and creation uses the monitor's effective DPI.
        let dpi = i32::try_from(unsafe { GetDpiForWindow(parent) }).unwrap_or(96);
        Self([(14, 400), (20, 600)].map(|(size, weight)| {
            // SAFETY: The face name is static and the returned font belongs to the panel.
            unsafe {
                CreateFontW(
                    -(size * dpi / 96),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    OUT_DEFAULT_PRECIS,
                    CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY,
                    0,
                    w!("Segoe UI Variable Text"),
                )
            }
        }))
    }

    pub(super) fn attach(&self, child: HWND, title: bool) {
        let font = self.0[usize::from(title)];
        if !font.is_invalid() {
            // SAFETY: The parent destroys the child before releasing its borrowed font.
            unsafe {
                SendMessageW(child, WM_SETFONT, Some(WPARAM(font.0.addr())), None);
            }
        }
    }
}

impl Drop for Type {
    fn drop(&mut self) {
        for font in self.0 {
            // SAFETY: No control still selects the font after parent teardown.
            unsafe {
                let _ = DeleteObject(font.into());
            }
        }
    }
}
