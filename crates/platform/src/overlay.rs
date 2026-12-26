use std::{error, fmt, mem, time::Duration};

use crate::{ActiveEdge, WindowBounds, window_snapshot::WindowScan, window_visibility};

use windows::{
    Win32::{
        Foundation::{
            COLORREF, E_INVALIDARG, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
        },
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            Input::KeyboardAndMouse::{
                MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey,
                VK_F10,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_TOPMOST, LWA_ALPHA,
                PostQuitMessage, RegisterClassW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetWindowPos, UnregisterClassW,
                WM_CLOSE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
                WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
    core::{Error as WinError, PCWSTR, w},
};

mod messages;

const WINDOW_CLASS: PCWSTR = w!("Seasons.Overlay");
const EXIT_HOTKEY_ID: i32 = 1;

#[derive(Debug)]
pub struct OverlayError {
    pub(crate) operation: &'static str,
    pub(crate) source: WinError,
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

pub struct Overlay<'window> {
    window: &'window Window,
    size: [u32; 2],
    bounds: RECT,
}

impl Overlay<'_> {
    /// Valid on the window thread for the duration of the callback.
    pub fn hwnd(&self) -> HWND {
        self.window.0
    }

    /// Client width and height in physical pixels.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Samples the foreground window's top edge within this overlay.
    pub fn active_edge(&self) -> Option<ActiveEdge> {
        window_visibility::edge(self.hwnd(), self.bounds)
    }

    /// Writes the snapshot in Z order. Returns false if the window set changed during traversal.
    pub(crate) fn window_bounds(
        &self,
        scan: &mut WindowScan,
        out: &mut Vec<WindowBounds>,
    ) -> Result<bool, OverlayError> {
        scan.collect(self.hwnd(), self.bounds, out)
            .map_err(|source| OverlayError {
                operation: "EnumWindows",
                source,
            })
    }

    /// Processes window messages during the wait. Returns false on an exit request.
    pub fn wait(&self, timeout: Duration) -> Result<bool, OverlayError> {
        messages::wait(self.hwnd(), timeout)
    }
}

/// Shows a composition window and runs the callback on its owning thread.
/// Call once at process startup, before creating windows.
pub fn with_overlay<E: From<OverlayError>>(
    run: impl FnOnce(&Overlay<'_>) -> Result<(), E>,
) -> Result<(), E> {
    // SAFETY: Sets the process default without dereferencing any pointers.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.map_err(
        |source| OverlayError {
            operation: "SetProcessDpiAwarenessContext (Per-Monitor V2)",
            source,
        },
    )?;
    let bounds = primary_monitor_bounds()?;
    let size = monitor_size(bounds)?;
    let class = WindowClass::register()?;
    let origin = POINT {
        x: bounds.left,
        y: bounds.top,
    };
    let window = Window::create(&class, origin, size)?;
    let _hotkey = ExitHotkey::register(&window)?;
    window.show()?;
    run(&Overlay {
        window: &window,
        size: size.map(|extent| extent as u32),
        bounds,
    })
}

fn monitor_size(bounds: RECT) -> Result<[i32; 2], OverlayError> {
    let width = bounds.right.checked_sub(bounds.left);
    let height = bounds.bottom.checked_sub(bounds.top);
    match (width, height) {
        (Some(width), Some(height)) if width > 0 && height > 0 => Ok([width, height]),
        _ => Err(OverlayError {
            operation: "Read monitor dimensions",
            source: WinError::from_hresult(E_INVALIDARG),
        }),
    }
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

struct Window(HWND);

impl Window {
    fn create(
        class: &WindowClass,
        origin: POINT,
        [width, height]: [i32; 2],
    ) -> Result<Self, OverlayError> {
        let styles = WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_LAYERED
            | WS_EX_TRANSPARENT
            | WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE;
        // SAFETY: The registered class is live and names are static UTF-16 strings.
        let hwnd = unsafe {
            CreateWindowExW(
                styles,
                WINDOW_CLASS,
                w!("Seasons Overlay"),
                WS_POPUP,
                origin.x,
                origin.y,
                width,
                height,
                None,
                None,
                Some(class.0),
                None,
            )
        }
        .map_err(|source| OverlayError {
            operation: "CreateWindowExW",
            source,
        })?;
        Ok(Self(hwnd))
    }

    fn show(&self) -> Result<(), OverlayError> {
        // SAFETY: The owned window has WS_EX_LAYERED and is still hidden.
        unsafe { SetLayeredWindowAttributes(self.0, COLORREF(0), u8::MAX, LWA_ALPHA) }.map_err(
            |source| OverlayError {
                operation: "SetLayeredWindowAttributes",
                source,
            },
        )?;
        // SAFETY: The HWND belongs to the calling thread. Its position and size are already set.
        unsafe {
            SetWindowPos(
                self.0,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        }
        .map_err(|source| OverlayError {
            operation: "SetWindowPos",
            source,
        })
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: The calling thread owns the live window; WM_CLOSE only ends the loop.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

struct ExitHotkey<'window>(&'window Window);

impl<'window> ExitHotkey<'window> {
    fn register(window: &'window Window) -> Result<Self, OverlayError> {
        // SAFETY: The target window belongs to this thread and the ID is in the application range.
        unsafe {
            RegisterHotKey(
                Some(window.0),
                EXIT_HOTKEY_ID,
                MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                u32::from(VK_F10.0),
            )
        }
        .map_err(|source| OverlayError {
            operation: "RegisterHotKey (Ctrl+Alt+Shift+F10)",
            source,
        })?;
        Ok(Self(window))
    }
}

impl Drop for ExitHotkey<'_> {
    fn drop(&mut self) {
        // SAFETY: Registration succeeded, and the borrowed window remains live.
        let _ = unsafe { UnregisterHotKey(Some(self.0.0), EXIT_HOTKEY_ID) };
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
