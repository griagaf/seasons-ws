use std::{error, fmt, mem};
use windows::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint},
    UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
};
use windows::core::Error as WinError;

#[derive(Debug)]
pub struct OverlayError {
    operation: &'static str,
    source: WinError,
}

impl fmt::Display for OverlayError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}: {}", self.operation, self.source)
    }
}

impl error::Error for OverlayError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        Some(&self.source)
    }
}

/// Runs the overlay on the calling thread. Call once at process startup, before creating windows.
pub fn run_overlay() -> Result<(), OverlayError> {
    // SAFETY: Sets the process default without dereferencing any pointers.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.map_err(
        |source| OverlayError {
            operation: "SetProcessDpiAwarenessContext (Per-Monitor V2)",
            source,
        },
    )?;
    let _bounds = primary_monitor_bounds()?;
    Ok(())
}

fn primary_monitor_bounds() -> Result<RECT, OverlayError> {
    // SAFETY: An origin point selects the primary monitor, with a primary fallback.
    let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: info is writable and advertises the size of MONITORINFO.
    unsafe { GetMonitorInfoW(monitor, &mut info) }
        .ok()
        .map_err(|source| OverlayError {
            operation: "GetMonitorInfoW (primary monitor)",
            source,
        })?;
    Ok(info.rcMonitor)
}
