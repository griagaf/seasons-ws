//! One native keyboard tick per metadata step.
use super::paint::Part;
use super::{Panel, input};
use crate::OverlayError;
use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::{
            Controls::{
                InitCommonControls, TBM_SETPOS, TBM_SETRANGEMAX, TBS_NOTICKS, TRACKBAR_CLASSW,
            },
            WindowsAndMessaging::{
                GW_HWNDPREV, GetWindow, SendMessageW, SetWindowTextW, WS_TABSTOP,
            },
        },
    },
    core::{HSTRING, w},
};

impl Panel {
    pub(super) fn slider(
        &mut self,
        label: &str,
        top: i32,
        grid: [u16; 2],
        value: i32,
    ) -> Result<(), OverlayError> {
        // SAFETY: Initializes process-wide built-in controls on the GUI thread.
        unsafe {
            InitCommonControls();
        }
        let caption = self.child(w!("STATIC"), label, 0, [20, top, 244, 20])?;
        super::paint::install(caption, Part::Caption);
        let number = self.child(w!("STATIC"), &value.to_string(), 2, [268, top, 72, 20])?;
        super::paint::install(number, Part::Readout);
        let style = WS_TABSTOP.0.cast_signed() | TBS_NOTICKS.cast_signed();
        let bar = self.child(TRACKBAR_CLASSW, label, style, [16, top + 20, 328, 24])?;
        // SAFETY: The live trackbar accepts integer-only range and position messages.
        unsafe {
            SendMessageW(
                bar,
                TBM_SETRANGEMAX,
                None,
                Some(LPARAM(isize::try_from(grid[0]).unwrap_or_default())),
            );
            SendMessageW(
                bar,
                TBM_SETPOS,
                Some(WPARAM(1)),
                Some(LPARAM(isize::try_from(grid[1]).unwrap_or_default())),
            );
        }
        super::paint::install(bar, Part::Rail);
        self.2.push(bar);
        Ok(())
    }

    /// Takes the latest slider ID and position.
    #[must_use]
    pub fn slide(&self) -> Option<(usize, u16)> {
        const TBM_GETPOS: u32 = windows::Win32::UI::WindowsAndMessaging::WM_USER;
        let source = input::SLIDE.take();
        if source == 0 {
            return None;
        }
        let index = self.2.iter().position(|h| h.0.addr() == source)?;
        // SAFETY: The handle belongs to a live child and the query uses no pointers.
        let pos = unsafe { SendMessageW(self.2[index], TBM_GETPOS, None, None) };
        Some((index + 1, u16::try_from(pos.0).ok()?))
    }

    /// Updates the adjacent readout without interrupting mouse capture.
    pub fn value(&self, id: usize, value: i32) {
        let Some(child) = id.checked_sub(1).and_then(|index| self.2.get(index)) else {
            return;
        };
        // SAFETY: The preceding sibling in creation order is the numeric static control.
        unsafe {
            // Native trackbars invalidate only their own thumb bounds during a drag.
            // Our round thumb also covers pixels outside that rectangle.
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(*child), None, false);
            if let Ok(label) = GetWindow(*child, GW_HWNDPREV) {
                let _ = SetWindowTextW(label, &HSTRING::from(value.to_string()));
            }
        }
    }
}
