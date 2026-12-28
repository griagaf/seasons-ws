use std::{error, fmt};

use crate::{WindowBounds, window_snapshot};

use windows::{
    Win32::{
        Foundation::{
            COLORREF, E_INVALIDARG, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
            Input::KeyboardAndMouse::{
                GetAsyncKeyState, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey,
                UnregisterHotKey, VK_ESCAPE, VK_F10, VK_SHIFT,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, GetCursorPos, HWND_TOPMOST,
                LWA_ALPHA, PostQuitMessage, RegisterClassW, SWP_NOACTIVATE, SWP_SHOWWINDOW,
                SetLayeredWindowAttributes, SetWindowPos, UnregisterClassW, WM_CLOSE,
                WM_DISPLAYCHANGE, WM_DPICHANGED, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
                WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
                WS_POPUP,
            },
        },
    },
    core::{Error as WinError, PCWSTR, w},
};

mod messages;
mod monitors;

const WINDOW_CLASS: PCWSTR = w!("Seasons.Overlay");
const EXIT_HOTKEY_ID: i32 = 1;

#[derive(Debug)]
/// A desktop operation and its underlying Windows error.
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

/// Borrowed composition surface valid for one monitor session.
pub struct Overlay<'window> {
    window: &'window Window,
    size: [u32; 2],
    bounds: RECT,
}

impl Overlay<'_> {
    /// Valid on the window thread for the duration of the callback.
    #[must_use]
    pub fn hwnd(&self) -> HWND {
        self.window.0
    }

    /// Client width and height in physical pixels.
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// Physical desktop origin, including monitors left of or above the primary.
    #[must_use]
    pub fn origin(&self) -> [i32; 2] {
        [self.bounds.left, self.bounds.top]
    }

    /// Converts intersecting desktop rectangles to local physical pixels in Z order.
    pub fn local_windows<'a>(
        &'a self,
        snapshot: &'a [WindowBounds],
    ) -> impl Iterator<Item = WindowBounds> + 'a {
        snapshot
            .iter()
            .filter_map(|&bounds| window_snapshot::relative_bounds(bounds, self.bounds))
    }
}

pub use messages::wait;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// State of the rolling gesture keys during a single input sample.
pub enum MoldKey {
    /// Shift is up.
    Released,
    /// Shift is down and capture is permitted.
    Held,
    /// Escape requests cancellation, regardless of Shift.
    Cancelled,
}

/// Poll once per frame without registering or consuming either key.
#[must_use]
pub fn mold_key() -> MoldKey {
    // SAFETY: Both virtual-key codes are valid. No pointers or handles are passed.
    unsafe {
        if GetAsyncKeyState(i32::from(VK_ESCAPE.0)) < 0 {
            MoldKey::Cancelled
        } else if GetAsyncKeyState(i32::from(VK_SHIFT.0)) >= 0 {
            MoldKey::Released
        } else {
            MoldKey::Held
        }
    }
}

/// Desktop pixels on the `PMv2` overlay thread. The input desktop may be unavailable.
#[must_use]
pub fn cursor_position() -> Option<[i32; 2]> {
    let mut point = POINT::default();
    // SAFETY: point is writable for the synchronous call and Windows does not retain it.
    unsafe { GetCursorPos(&raw mut point) }.ok()?;
    Some([point.x, point.y])
}

#[derive(Debug, PartialEq, Eq)]
/// Reason the application returned control to the monitor manager.
pub enum SessionEnd {
    /// Terminate the message loop and release all windows.
    Exit,
    /// Recreate surfaces for the new display topology.
    DisplaysChanged,
}

/// Shows one composition window per monitor and runs the callback on its owning thread.
/// Call once at process startup, before creating windows.
///
/// # Errors
/// Propagates native startup errors and failures returned by the callback.
pub fn with_overlays<E: From<OverlayError>>(
    mut run: impl FnMut(&[Overlay<'_>]) -> Result<SessionEnd, E>,
) -> Result<(), E> {
    // SAFETY: Sets the process default without dereferencing any pointers.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.map_err(
        |source| OverlayError {
            operation: "SetProcessDpiAwarenessContext (Per-Monitor V2)",
            source,
        },
    )?;
    let class = WindowClass::register()?;
    let _hotkey = ExitHotkey::register()?;
    loop {
        let Ok(bounds) = monitors::enumerate() else {
            // A topology transition can briefly leave the desktop without a display.
            if wait(std::time::Duration::from_millis(250))? == Some(SessionEnd::Exit) {
                return Ok(());
            }
            continue;
        };
        if session(&class, bounds, &mut run)? == SessionEnd::Exit {
            return Ok(());
        }
    }
}

fn session<E: From<OverlayError>>(
    class: &WindowClass,
    bounds: Vec<RECT>,
    run: impl FnOnce(&[Overlay<'_>]) -> Result<SessionEnd, E>,
) -> Result<SessionEnd, E> {
    let mut windows = Vec::with_capacity(bounds.len());
    for &rect in &bounds {
        let size = monitor_size(rect)?;
        let origin = POINT {
            x: rect.left,
            y: rect.top,
        };
        windows.push((Window::create(class, origin, size)?, size));
    }
    let mut overlays = Vec::with_capacity(windows.len());
    for ((window, size), bounds) in windows.iter().zip(bounds) {
        window.show(bounds, *size)?;
        overlays.push(Overlay {
            window,
            size: size.map(i32::cast_unsigned),
            bounds,
        });
    }
    run(&overlays)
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
        if unsafe { RegisterClassW(&raw const class) } == 0 {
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

    fn show(&self, bounds: RECT, [width, height]: [i32; 2]) -> Result<(), OverlayError> {
        // SAFETY: The owned window has WS_EX_LAYERED and is still hidden.
        unsafe { SetLayeredWindowAttributes(self.0, COLORREF(0), u8::MAX, LWA_ALPHA) }.map_err(
            |source| OverlayError {
                operation: "SetLayeredWindowAttributes",
                source,
            },
        )?;
        // SAFETY: The HWND belongs to the calling thread. PMv2 uses physical pixels.
        unsafe {
            SetWindowPos(
                self.0,
                Some(HWND_TOPMOST),
                bounds.left,
                bounds.top,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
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

struct ExitHotkey;

impl ExitHotkey {
    fn register() -> Result<Self, OverlayError> {
        // SAFETY: The hotkey targets this thread and the ID is in the application range.
        unsafe {
            RegisterHotKey(
                None,
                EXIT_HOTKEY_ID,
                MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                u32::from(VK_F10.0),
            )
        }
        .map_err(|source| OverlayError {
            operation: "RegisterHotKey (Ctrl+Alt+Shift+F10)",
            source,
        })?;
        Ok(Self)
    }
}

impl Drop for ExitHotkey {
    fn drop(&mut self) {
        // SAFETY: Registration succeeded, and the registering thread is still live.
        let _ = unsafe { UnregisterHotKey(None, EXIT_HOTKEY_ID) };
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if matches!(message, WM_DISPLAYCHANGE | WM_DPICHANGED) {
        messages::display_changed();
        return LRESULT(0);
    }
    if message == WM_CLOSE {
        // SAFETY: Posts WM_QUIT to the current thread without touching the owned HWND.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    // SAFETY: The OS supplied the HWND and message parameters to this window procedure.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}
