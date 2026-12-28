//! Shell icon owned by the service window across monitor changes.
use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::HWND,
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                IDI_APPLICATION, KillTimer, LoadIconW, RegisterWindowMessageW, SetTimer, WM_APP,
                WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER,
            },
        },
    },
    core::w,
};

const CLICK: u32 = WM_APP + 2;
const RETRY: usize = 1;
thread_local! {
    static REQUESTED:Cell<bool>=const{Cell::new(false)};
    static OWNER:Cell<HWND>=Cell::default();
    static RESTART:Cell<u32>=const{Cell::new(0)};
}

pub(super) struct Tray(HWND);

impl Tray {
    pub(super) fn new(hwnd: HWND) -> Self {
        // SAFETY: The registered message has a static system name.
        RESTART.set(unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
        OWNER.set(hwnd);
        install(hwnd);
        Self(hwnd)
    }
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: u32::try_from(size_of::<NOTIFYICONDATAW>()).unwrap_or_default(),
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

fn install(hwnd: HWND) {
    let mut icon = data(hwnd);
    icon.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    icon.uCallbackMessage = CLICK;
    // SAFETY: The system application icon is shared and does not require destruction.
    let Ok(handle) = (unsafe { LoadIconW(None, IDI_APPLICATION) }) else {
        return;
    };
    icon.hIcon = handle;
    for (unit, ch) in icon.szTip.iter_mut().zip("Seasons".encode_utf16()) {
        *unit = ch;
    }
    // SAFETY: The structure owns its strings. The live host receives both callbacks.
    unsafe {
        if Shell_NotifyIconW(NIM_ADD, &raw const icon).as_bool() {
            let _ = KillTimer(Some(hwnd), RETRY);
        } else {
            SetTimer(Some(hwnd), RETRY, 2000, None);
        }
    }
}

pub(super) fn notify(hwnd: HWND, message: u32, id: usize, data: isize) {
    if hwnd != OWNER.get() {
        return;
    }
    if message == super::instance::OPEN
        || message == CLICK
            && id == 1
            && matches!(u32::try_from(data).ok(), Some(WM_LBUTTONUP | WM_RBUTTONUP))
    {
        REQUESTED.set(true);
    }
    if (message != 0 && message == RESTART.get()) || (message == WM_TIMER && id == RETRY) {
        install(hwnd);
    }
}

pub(super) fn poll() {
    if REQUESTED.replace(false)
        && let Err(error) = super::menu::show(OWNER.get())
    {
        crate::show_error(&error.to_string());
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        OWNER.set(HWND::default());
        let icon = data(self.0);
        // SAFETY: The host still exists. Explorer may have already dropped the icon.
        unsafe {
            let _ = KillTimer(Some(self.0), RETRY);
            let _ = Shell_NotifyIconW(NIM_DELETE, &raw const icon);
        }
    }
}
