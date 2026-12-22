use std::{error, fmt, mem};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            WindowsAndMessaging::{
                DefWindowProcW, PostQuitMessage, RegisterClassW, UnregisterClassW, WM_CLOSE,
                WNDCLASSW,
            },
        },
    },
    core::{Error as WinError, PCWSTR, w},
};

const WINDOW_CLASS: PCWSTR = w!("Seasons.Overlay");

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
    let _class = WindowClass::register()?;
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

struct WindowClass(HINSTANCE);

impl WindowClass {
    fn register() -> Result<Self, OverlayError> {
        // SAFETY: A null name requests the current executable's module handle.
        let module =
            unsafe { GetModuleHandleW(PCWSTR::null()) }.map_err(|source| OverlayError {
                operation: "GetModuleHandleW",
                source,
            })?;
        let class = WNDCLASSW {
            hInstance: HINSTANCE(module.0),
            lpfnWndProc: Some(window_proc),
            lpszClassName: WINDOW_CLASS,
            ..Default::default()
        };
        // SAFETY: class is initialized, with a static class name and callback.
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err(OverlayError {
                operation: "RegisterClassW",
                source: WinError::from_thread(),
            });
        }
        Ok(Self(class.hInstance))
    }
}

impl Drop for WindowClass {
    fn drop(&mut self) {
        // SAFETY: The class was registered with this module and outlives its window.
        let _ = unsafe { UnregisterClassW(WINDOW_CLASS, Some(self.0)) };
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_CLOSE {
        // SAFETY: Posts WM_QUIT to the current thread without touching the owned HWND.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    // SAFETY: The OS supplied the HWND and message parameters to this window procedure.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}
