//! Physical work area and tray exclusion rectangle for one opening.
use windows::Win32::{
    Foundation::{POINT, RECT, SIZE},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect},
    UI::WindowsAndMessaging::{CalculatePopupWindowPosition, TPM_RIGHTALIGN, TPM_WORKAREA},
};

/// Tray anchor and nearest work area in physical desktop pixels.
pub(super) struct Placement {
    pub(super) anchor: RECT,
    pub(super) work: RECT,
}

impl Placement {
    /// Queries Explorer on each opening to follow taskbar moves and restarts.
    #[must_use]
    pub(super) fn current() -> Self {
        let anchor = super::super::menu::anchor(super::super::tray::owner());
        let mut info = MONITORINFO {
            cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or_default(),
            ..Default::default()
        };
        // SAFETY: Both rectangles are live and the monitor information is sized.
        unsafe {
            let monitor = MonitorFromRect(&raw const anchor, MONITOR_DEFAULTTONEAREST);
            let _ = GetMonitorInfoW(monitor, &raw mut info);
        }
        Self {
            anchor,
            work: info.rcWork,
        }
    }

    /// Physical left, top, width and height clipped to the work area.
    #[must_use]
    pub(super) fn bounds(&self, width: i32, height: i32) -> [i32; 4] {
        let r = self.anchor;
        let point = POINT {
            x: r.left.midpoint(r.right),
            y: r.top.midpoint(r.bottom),
        };
        let w = self.work;
        let cx = width.min((w.right - w.left).max(1));
        let cy = height.min((w.bottom - w.top).max(1));
        let size = SIZE { cx, cy };
        let mut rect = r;
        // SAFETY: Windows reads the anchor, size and exclusion zone synchronously.
        let _ = unsafe {
            CalculatePopupWindowPosition(
                &raw const point,
                &raw const size,
                (TPM_RIGHTALIGN | TPM_WORKAREA).0,
                Some(&raw const r),
                &raw mut rect,
            )
        };
        [
            rect.left
                .clamp(w.left, w.right.saturating_sub(cx).max(w.left)),
            rect.top
                .clamp(w.top, w.bottom.saturating_sub(cy).max(w.top)),
            cx,
            cy,
        ]
    }
}

impl Placement {
    pub(super) fn scale(&self, dpi: u32, logical_height: i32) -> i32 {
        let width = self.work.right.saturating_sub(self.work.left);
        let height = self.work.bottom.saturating_sub(self.work.top);
        let max_width = width.saturating_mul(96) / 360;
        let max_height = height.saturating_mul(96) / logical_height.max(1);
        i32::try_from(dpi)
            .unwrap_or(96)
            .min(max_width)
            .min(max_height)
            .max(1)
    }
}
