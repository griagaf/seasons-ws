//! Shell icon owned by the service window across monitor changes.
use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::HWND,
        UI::{
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                CreateIcon, HICON, KillTimer, RegisterWindowMessageW, SetTimer, WM_APP,
                WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER,
            },
        },
    },
    core::{Owned, w},
};

const CLICK: u32 = WM_APP + 2;
const RETRY: usize = 1;
thread_local! {
    static ICON_PRESS:Cell<Option<bool>>=const{Cell::new(None)};
    static OPEN_PANEL: Cell<Option<bool>> = const {Cell::new(None)};
    static REQUESTED: Cell<bool> = const { Cell::new(false) };
    static OWNER: Cell<HWND> = Cell::default();
    static RESTART: Cell<u32> = const { Cell::new(0) };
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

fn snowflake() -> windows::core::Result<Owned<HICON>> {
    // Transparent background, white branches and a dark outline on light taskbars.
    let rows: [u16; 16] = [
        0x0000, 0x0180, 0x0990, 0x05a0, 0x23c4, 0x318c, 0x1db8, 0x07e0, 0x07e0, 0x1db8, 0x318c,
        0x23c4, 0x05a0, 0x0990, 0x0180, 0x0000,
    ];
    let mut mask = [[u8::MAX; 2]; 16];
    for (row, out) in rows.array_windows::<3>().zip(mask.iter_mut().skip(1)) {
        let filled = row.iter().fold(0, |bits, unit| bits | unit);
        *out = (!(filled | filled << 1 | filled >> 1)).to_be_bytes();
    }
    let pixels = rows.map(u16::to_be_bytes);
    // SAFETY: Two aligned scan bytes per row for each of the two monochrome 16x16 planes.
    let icon = unsafe {
        CreateIcon(
            None,
            16,
            16,
            1,
            1,
            mask.as_flattened().as_ptr(),
            pixels.as_flattened().as_ptr(),
        )
    }?;
    // SAFETY: CreateIcon returned an exclusive icon. The shell copies it synchronously.
    Ok(unsafe { Owned::new(icon) })
}

fn install(hwnd: HWND) {
    let mut icon = data(hwnd);
    icon.uFlags = NIF_ICON | NIF_TIP | NIF_MESSAGE;
    icon.uCallbackMessage = CLICK;
    let Ok(handle) = snowflake() else { return };
    icon.hIcon = *handle;
    for (unit, ch) in icon.szTip.iter_mut().zip("Seasons".encode_utf16()) {
        *unit = ch;
    }
    // SAFETY: The structure owns its strings. The live host receives both callbacks.
    unsafe {
        if Shell_NotifyIconW(NIM_ADD, &raw const icon).as_bool()
            || Shell_NotifyIconW(NIM_MODIFY, &raw const icon).as_bool()
        {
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
    if message == super::instance::OPEN {
        request_panel();
    }
    if message == CLICK && id == 1 {
        match u32::try_from(data).ok() {
            Some(WM_LBUTTONDOWN) => ICON_PRESS.set(Some(super::panel::input::visible())),
            Some(WM_LBUTTONUP) => {
                if ICON_PRESS.take() != Some(true) || super::panel::input::visible() {
                    OPEN_PANEL.set(Some(true));
                }
            }
            Some(WM_RBUTTONUP) => REQUESTED.set(true),
            _ => {}
        }
    }
    if message == WM_TIMER {
        super::power::retry(hwnd, id);
    }
    if (message != 0 && message == RESTART.get()) || (message == WM_TIMER && id == RETRY) {
        install(hwnd);
    }
}

pub(super) fn owner() -> HWND {
    OWNER.get()
}
/// Returns Some(true) to toggle by mouse or Some(false) for an explicit open.
#[must_use]
pub fn panel_request() -> Option<bool> {
    OPEN_PANEL.take()
}

pub(super) fn request_panel() {
    OPEN_PANEL.set(Some(false));
}

pub(super) fn pending() -> bool {
    OPEN_PANEL.get().is_some()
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

#[test]
fn icon_can_be_recreated_and_released() -> windows::core::Result<()> {
    for _ in 0..3 {
        let icon = snowflake()?;
        assert!(!icon.is_invalid());
    }
    Ok(())
}
