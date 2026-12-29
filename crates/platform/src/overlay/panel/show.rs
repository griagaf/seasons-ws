//! Tray positioning, activation and focus restoration.
use super::{Panel, placement::Placement};
use crate::OverlayError;
use windows::Win32::UI::WindowsAndMessaging::{
    AW_BLEND, AW_HIDE, AnimateWindow, SPI_GETCLIENTAREAANIMATION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetFocus, SetFocus},
    WindowsAndMessaging::{
        HWND_TOPMOST, SW_SHOW, SWP_NOACTIVATE, SetForegroundWindow, SetWindowPos, ShowWindow,
    },
};

impl Panel {
    /// Shows the completed layout and focuses a one-based row.
    ///
    /// # Errors
    /// Returns an error when the desktop rejects the requested placement.
    pub fn show(&self, height: i32, focus: usize, animate: bool) -> Result<(), OverlayError> {
        let [x, y, w, h] = Placement::current().bounds(self.pixels(360), self.pixels(height));
        // SAFETY: The root owns all focus targets, on this thread.
        unsafe {
            SetWindowPos(self.0, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE).map_err(
                |source| OverlayError {
                    operation: "SetWindowPos (panel)",
                    source,
                },
            )?;
            if !animate || !fade(self.0, false) {
                let _ = ShowWindow(self.0, SW_SHOW);
            }
        }
        self.activate(focus);
        Ok(())
    }

    /// Activates the existing window and restores the requested tab stop.
    pub fn activate(&self, focus: usize) {
        let target = self.2.get(focus.saturating_sub(1)).or(self.2.first());
        // SAFETY: Each target belongs to this live popup on the calling thread.
        unsafe {
            let _ = SetForegroundWindow(self.0);
            if let Some(hwnd) = target {
                let _ = SetFocus(Some(*hwnd));
            }
        }
    }

    /// Returns the one-based row with keyboard focus.
    #[must_use]
    pub fn focus(&self) -> Option<usize> {
        // SAFETY: This reads the focus on the GUI thread without changing it.
        let current = unsafe { GetFocus() };
        self.2
            .iter()
            .position(|&child| child == current)
            .map(|i| i + 1)
    }
}

#[test]
fn hidden_dialog_releases_class_and_children() -> Result<(), OverlayError> {
    use windows::Win32::UI::WindowsAndMessaging::{GetDlgItem, SendMessageW, WM_KEYDOWN};
    for _ in 0..3 {
        let mut window = Panel::new(400)?;
        window.push("Test", super::Row::Switch(true), 16)?;
        window.push("Test", super::Row::Slider(10, 4, 20), 52)?;
        // SAFETY: The first live child is a checkbox and BM_CLICK needs no input pointers.
        unsafe {
            windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                window.2[0],
                windows::Win32::UI::WindowsAndMessaging::BM_CLICK,
                None,
                None,
            );
        }
        assert_eq!(window.click(), Some(1));
        super::input::receive(windows::Win32::UI::WindowsAndMessaging::WM_COMMAND, 1, 1);
        assert_eq!(window.click(), None);
        assert_eq!(window.click(), None);
        assert_eq!(window.slide(), None);
        // SAFETY: The second child ID names the slider. The keystroke has no pointer arguments.
        unsafe {
            let slider = GetDlgItem(Some(window.0), 2).map_err(|source| OverlayError {
                operation: "GetDlgItem",
                source,
            })?;
            assert_eq!(slider, window.2[1]);
            SendMessageW(slider, WM_KEYDOWN, Some(super::WPARAM(0x27)), None);
        }
        assert_eq!(window.slide(), Some((2, 5)));
        window.value(2, 25);
        assert_eq!(window.slide(), None);
        assert!(!window.dismissed());
    }
    Ok(())
}

#[test]
fn negative_monitor_with_side_taskbar() {
    use windows::Win32::Foundation::RECT;
    let placement = Placement {
        anchor: RECT {
            left: -1600,
            right: -1560,
            top: 700,
            bottom: 740,
        },
        work: RECT {
            left: -1560,
            top: 0,
            right: 0,
            bottom: 800,
        },
    };
    assert_eq!(placement.scale(192, 500), 153);
    assert_eq!(placement.scale(120, 500), 120);
    let [x, y, w, h] = placement.bounds(540, 950);
    assert!((-1560..=-540).contains(&x));
    assert_eq!([y, w, h], [0, 540, 800]);
}

pub(super) fn fade(hwnd: super::HWND, hide: bool) -> bool {
    let mut enabled = windows::core::BOOL::default();
    if super::theme::PALETTE.get().contrast {
        return false;
    }
    // SAFETY: The flag is a BOOL output and the popup belongs to this thread.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut enabled).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        );
        let flags = if hide { AW_HIDE | AW_BLEND } else { AW_BLEND };
        enabled.as_bool() && AnimateWindow(hwnd, 150, flags).is_ok()
    }
}
