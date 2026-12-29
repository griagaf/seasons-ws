//! Native tray flyout on the message pump thread.
mod controls;
mod font;
pub(super) mod input;
mod paint;
mod rail;
mod show;
mod slider;
mod theme;
pub use controls::Row;
mod placement;

use std::cell::Cell;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, IDC_ARROW, LoadCursorW, RegisterClassW,
            UnregisterClassW, WM_ACTIVATE, WM_CLOSE, WNDCLASSW, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW,
            WS_EX_TOPMOST, WS_POPUP,
        },
    },
    core::{Error, w},
};

const CLASS: windows::core::PCWSTR = w!("Seasons.Panel");
thread_local! {
    static DISMISS: Cell<bool> = const {Cell::new(false)};
}

/// Owns the popup and all child controls on the tray thread.
pub struct Panel(
    HWND,
    windows::Win32::Foundation::HINSTANCE,
    Vec<HWND>,
    font::Type,
    i32,
);

impl Panel {
    /// Requests the same animated dismissal as Escape on toggle.
    pub fn close(&self) {
        DISMISS.set(true);
    }

    /// True after deactivation, Escape or a system close request.
    #[must_use]
    pub fn dismissed(&self) -> bool {
        DISMISS.get()
    }

    /// Listen for one modified letter, digit or function key in this flyout.
    pub fn record(&self) {
        input::RECORD.set(true);
    }

    /// Takes a completed chord without installing a hook.
    #[must_use]
    pub fn shortcut(&self) -> Option<String> {
        input::KEY.take()
    }

    /// Takes the clicked control ID on the tray thread.
    #[must_use]
    pub fn click(&self) -> Option<usize> {
        let (id, source) = input::INPUT.take()?;
        let child = self.2.get(id.checked_sub(1)?)?;
        (child.0.addr() == source).then_some(id)
    }

    /// Allocates a hidden popup beside the notification icon.
    /// # Errors
    /// Returns the native class registration or window creation failure.
    pub fn new(height_units: i32) -> Result<Self, super::OverlayError> {
        Self::create(height_units).map_err(|source| super::OverlayError {
            operation: "CreateWindowExW (panel)",
            source,
        })
    }

    fn create(height_units: i32) -> windows::core::Result<Self> {
        let [x, y, width, height] = placement::Placement::current().bounds(360, 400);
        // SAFETY: Class and window belong to the calling thread and use static names.
        unsafe {
            let module = GetModuleHandleW(None)?.into();
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: module,
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            };
            if RegisterClassW(&raw const class) == 0 {
                return Err(Error::from_thread());
            }
            let result = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                CLASS,
                w!("Seasons"),
                WS_POPUP | WS_CLIPCHILDREN,
                x,
                y,
                width,
                height,
                None,
                None,
                Some(module),
                None,
            );
            if result.is_err() {
                let _ = UnregisterClassW(CLASS, Some(module));
            }
            let hwnd = result?;
            theme::configure(hwnd);
            input::ROOT.set(hwnd);
            DISMISS.set(false);
            let dpi = placement::Placement::current().scale(GetDpiForWindow(hwnd), height_units);
            Ok(Self(hwnd, module, Vec::new(), font::Type::new(dpi), dpi))
        }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        if self.dismissed() {
            show::fade(self.0, true);
        }
        input::ROOT.set(HWND::default());
        input::RECORD.set(false);
        input::KEY.take();
        input::INPUT.take();
        input::SLIDE.take();
        // SAFETY: Only this owner destroys the window, before releasing the class.
        unsafe {
            let _ = DestroyWindow(self.0);
            let _ = UnregisterClassW(CLASS, Some(self.1));
        }
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_CLOSE || (msg == WM_ACTIVATE && w.0.trailing_zeros() >= 16) {
        DISMISS.set(true);
        return LRESULT(0);
    }
    if msg == windows::Win32::UI::WindowsAndMessaging::WM_PAINT {
        theme::background(hwnd);
        return LRESULT(0);
    }
    if matches!(
        msg,
        windows::Win32::UI::WindowsAndMessaging::WM_SETTINGCHANGE
            | windows::Win32::UI::WindowsAndMessaging::WM_THEMECHANGED
            | windows::Win32::UI::WindowsAndMessaging::WM_SYSCOLORCHANGE
    ) {
        DISMISS.set(true);
    }
    input::receive(msg, w.0, l.0);
    // SAFETY: Unhandled messages retain the original dispatch arguments.
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}
