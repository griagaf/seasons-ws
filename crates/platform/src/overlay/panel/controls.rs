//! Child creation in logical pixels and native tab order.
use super::{HWND, Panel};
use crate::OverlayError;
use windows::{
    Win32::{
        Foundation::WPARAM,
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                BM_SETCHECK, BS_AUTOCHECKBOX, CreateWindowExW, HMENU, SendMessageW,
                WINDOW_EX_STYLE, WINDOW_STYLE, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
            },
        },
    },
    core::{HSTRING, PCWSTR, w},
};

/// A focusable row in the tray popup.
#[derive(Clone, Copy, Debug)]
pub enum Row {
    /// Momentary action.
    Button,
    /// A selected effect segment.
    Segment,
    /// Two-state checkbox.
    Switch(bool),
    /// Steps from zero through the inclusive maximum, with the displayed value.
    Slider(u16, u16, i32),
}

impl Panel {
    pub(super) fn pixels(&self, units: i32) -> i32 {
        // SAFETY: The panel is alive on its creating thread.
        let dpi = unsafe { GetDpiForWindow(self.0) };
        units
            .saturating_mul(i32::try_from(dpi).unwrap_or(96))
            .div_euclid(96)
    }

    /// Appends a named row in creation order.
    /// # Errors
    /// Returns the native child creation error.
    pub fn push(&mut self, label: &str, row: Row, top: i32) -> Result<(), OverlayError> {
        let style = match row {
            Row::Button => 0,
            Row::Segment => windows::Win32::UI::WindowsAndMessaging::BS_AUTORADIOBUTTON,
            Row::Switch(_) => BS_AUTOCHECKBOX,
            Row::Slider(max, position, value) => {
                return self.slider(label, top, [max, position], value);
            }
        };
        let hwnd = self.child(
            w!("BUTTON"),
            label,
            style | WS_TABSTOP.0.cast_signed(),
            [20, top, 320, 32],
        )?;
        if matches!(row, Row::Switch(true) | Row::Segment) {
            // SAFETY: This child is a live checkbox. The state is BST_CHECKED.
            unsafe {
                SendMessageW(hwnd, BM_SETCHECK, Some(WPARAM(1)), None);
            }
        }
        super::paint::install(
            hwnd,
            match row {
                Row::Switch(_) => 1,
                Row::Segment => 2,
                _ => 0,
            },
        );
        self.2.push(hwnd);
        Ok(())
    }

    pub(super) fn child(
        &self,
        class: PCWSTR,
        label: &str,
        style: i32,
        bounds: [i32; 4],
    ) -> Result<HWND, OverlayError> {
        let [x, y, width, height] = bounds.map(|unit| self.pixels(unit));
        let text = HSTRING::from(label);
        let id = self.2.len() + 1;
        // SAFETY: Parent owns the child. The system copies the temporary title on creation.
        let control = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                &text,
                WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style.cast_unsigned()),
                x,
                y,
                width,
                height,
                Some(self.0),
                Some(HMENU(std::ptr::without_provenance_mut(id))),
                Some(self.1),
                None,
            )
        }
        .map_err(|source| OverlayError {
            operation: "CreateWindowExW (control)",
            source,
        })?;
        self.3.attach(control, self.2.is_empty());
        Ok(control)
    }
}
