//! Child creation in logical pixels and native tab order.
use super::paint::Part;
use super::{HWND, Panel};
use crate::OverlayError;
use windows::{
    Win32::{
        Foundation::WPARAM,
        UI::WindowsAndMessaging::{
            BM_SETCHECK, BS_AUTOCHECKBOX, CreateWindowExW, HMENU, SendMessageW, WINDOW_EX_STYLE,
            WINDOW_STYLE, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
        },
    },
    core::{HSTRING, PCWSTR, w},
};

/// A focusable row in the tray popup.
#[derive(Clone, Copy, Debug)]
pub enum Row {
    /// Momentary action.
    Button,
    /// One half of the two-action footer, right side when true.
    Footer(bool),
    /// Two-state checkbox.
    Switch(bool),
    /// Steps from zero through the inclusive maximum, with the displayed value.
    Slider(u16, u16, i32),
}

impl Panel {
    pub(super) fn pixels(&self, units: i32) -> i32 {
        units.saturating_mul(self.4).div_euclid(96)
    }

    /// Adds the current effect heading outside the keyboard tab order.
    /// # Errors
    /// Returns the native static control creation error.
    pub fn section(&self, label: &str, top: i32) -> Result<(), OverlayError> {
        let heading = self.child(w!("STATIC"), label, 0, [20, top, 320, 24])?;
        super::paint::install(heading, Part::Caption);
        Ok(())
    }

    /// Appends a named row in creation order.
    /// # Errors
    /// Returns the native child creation error.
    pub fn push(&mut self, label: &str, row: Row, top: i32) -> Result<(), OverlayError> {
        let style = match row {
            Row::Button | Row::Footer(_) => 0,
            Row::Switch(_) => BS_AUTOCHECKBOX,
            Row::Slider(max, position, value) => {
                return self.slider(label, top, [max, position], value);
            }
        };
        let area = match row {
            Row::Footer(false) => [20, top, 156, 32],
            Row::Footer(true) => [184, top, 156, 32],
            _ => [20, top, 320, 32],
        };
        let hwnd = self.child(
            w!("BUTTON"),
            label,
            style | WS_TABSTOP.0.cast_signed(),
            area,
        )?;
        if matches!(row, Row::Switch(true)) {
            // SAFETY: This child is a live checkbox. The state is BST_CHECKED.
            unsafe {
                SendMessageW(hwnd, BM_SETCHECK, Some(WPARAM(1)), None);
            }
        }
        super::paint::install(
            hwnd,
            match row {
                Row::Switch(_) => Part::Switch,
                _ => Part::Action,
            },
        );
        self.2.push(hwnd);
        Ok(())
    }

    /// Synchronizes the state of a one-based switch row.
    pub fn set_checked(&self, id: usize, checked: bool) {
        if let Some(hwnd) = id.checked_sub(1).and_then(|i| self.2.get(i)) {
            // SAFETY: The control belongs to this panel and the message carries a scalar state.
            unsafe {
                SendMessageW(*hwnd, BM_SETCHECK, Some(WPARAM(usize::from(checked))), None);
            }
        }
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
        let id = if style.cast_unsigned() & WS_TABSTOP.0 == 0 {
            0
        } else {
            self.2.len() + 1
        };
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
