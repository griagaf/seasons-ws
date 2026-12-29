//! Tray positioning, activation and focus restoration.
use super::{Panel, placement::Placement};
use crate::OverlayError;
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{GetFocus, SetFocus},
    WindowsAndMessaging::{HWND_TOPMOST, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos},
};

impl Panel {
    /// Shows the completed layout and focuses a one-based row.
    ///
    /// # Errors
    /// Returns an error when the desktop rejects the requested placement.
    pub fn show(&self, height: i32, focus: usize) -> Result<(), OverlayError> {
        let [x, y, w, h] = Placement::current().bounds(self.pixels(360), self.pixels(height));
        let target = self.2.get(focus.saturating_sub(1)).or(self.2.first());
        // SAFETY: The root owns all focus targets, on this thread.
        unsafe {
            SetWindowPos(self.0, Some(HWND_TOPMOST), x, y, w, h, SWP_SHOWWINDOW).map_err(
                |source| OverlayError {
                    operation: "SetWindowPos (panel)",
                    source,
                },
            )?;
            let _ = SetForegroundWindow(self.0);
            if let Some(hwnd) = target {
                let _ = SetFocus(Some(*hwnd));
            }
        }
        Ok(())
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
    for _ in 0..3 {
        let mut window = Panel::new()?;
        window.push("Test", super::Row::Switch(true), 16)?;
        window.push("Test", super::Row::Slider(10, 4, 20), 52)?;
        assert_eq!(window.click(), None);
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
    let [x, y, w, h] = placement.bounds(540, 950);
    assert!((-1560..=-540).contains(&x));
    assert_eq!([y, w, h], [0, 540, 800]);
}
