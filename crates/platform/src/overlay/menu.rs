//! Native, per-monitor popup anchored to the notification area.
use crate::labels;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, RECT, WPARAM},
        UI::{
            Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect},
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, MF_CHECKED, MF_STRING, MF_UNCHECKED, PostMessageW,
                SetForegroundWindow, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPMPARAMS, TrackPopupMenuEx,
                WM_NULL,
            },
        },
    },
    core::{HSTRING, Owned},
};
const PAUSE: usize = 1;
const RUN: usize = 2;
const EXIT: usize = 3;
pub(super) fn anchor(hwnd: HWND) -> RECT {
    let id = NOTIFYICONIDENTIFIER {
        cbSize: u32::try_from(size_of::<NOTIFYICONIDENTIFIER>()).unwrap_or_default(),
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    // SAFETY: The identifier is sized and refers to our live tray host.
    if let Ok(rect) = unsafe { Shell_NotifyIconGetRect(&raw const id) } {
        return rect;
    }
    let [x, y] = super::cursor_position().unwrap_or_default();
    RECT {
        left: x,
        top: y,
        right: x,
        bottom: y,
    }
}
thread_local! {
    static STARTUP:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static CHANGE:std::cell::Cell<Option<bool>>=const{std::cell::Cell::new(None)};
}

/// Takes the pending startup selection on the overlay thread.
#[must_use]
pub fn startup_request() -> Option<bool> {
    CHANGE.take()
}

pub(crate) fn startup(enabled: bool) {
    STARTUP.set(enabled);
}

pub(super) fn show(hwnd: HWND) -> windows::core::Result<()> {
    let rect = anchor(hwnd);
    let params = TPMPARAMS {
        cbSize: u32::try_from(size_of::<TPMPARAMS>()).unwrap_or_default(),
        rcExclude: rect,
    };
    let language = usize::from(crate::russian());
    let label = if super::manually_paused() {
        labels::RESUME
    } else {
        labels::PAUSE
    };
    // SAFETY: The popup is newly created, holds only copied strings and is never attached.
    let menu = unsafe { Owned::new(CreatePopupMenu()?) };
    // SAFETY: The owner, menu and exclusion rectangle outlive the synchronous popup.
    unsafe {
        AppendMenuW(*menu, MF_STRING, PAUSE, &HSTRING::from(label[language]))?;
        let check = if STARTUP.get() {
            MF_CHECKED
        } else {
            MF_UNCHECKED
        };
        AppendMenuW(
            *menu,
            MF_STRING | check,
            RUN,
            &HSTRING::from(labels::START[language]),
        )?;
        AppendMenuW(
            *menu,
            MF_STRING,
            EXIT,
            &HSTRING::from(labels::EXIT[language]),
        )?;
        let _ = SetForegroundWindow(hwnd);
        let choice = TrackPopupMenuEx(
            *menu,
            (TPM_RETURNCMD | TPM_RIGHTBUTTON).0,
            rect.left.midpoint(rect.right),
            rect.top.midpoint(rect.bottom),
            hwnd,
            Some(&raw const params),
        );
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        match usize::try_from(choice.0).ok() {
            Some(PAUSE) => super::messages::toggle(),
            Some(RUN) => CHANGE.set(Some(!STARTUP.get())),
            Some(EXIT) => windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0),
            _ => {}
        }
        Ok(())
    }
}
