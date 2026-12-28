//! Display notifications on the persistent services window.
use super::OverlayError;
use std::cell::Cell;
use windows::Win32::{
    Foundation::{HANDLE, HWND, LPARAM, WPARAM},
    System::{
        Diagnostics::Debug::ReadProcessMemory,
        Power::{HPOWERNOTIFY, RegisterPowerSettingNotification},
        SystemServices::GUID_SESSION_DISPLAY_STATUS,
        Threading::GetCurrentProcess,
    },
    UI::WindowsAndMessaging::{
        DEVICE_NOTIFY_WINDOW_HANDLE, PBT_POWERSETTINGCHANGE, WM_POWERBROADCAST,
    },
};

thread_local! {
    static OFF:Cell<bool>=const{Cell::new(false)};
}

pub(super) fn sleeping() -> bool {
    OFF.get()
}

pub(super) fn listen(hwnd: HWND) -> Result<windows::core::Owned<HPOWERNOTIFY>, OverlayError> {
    // SAFETY: The host window lives beyond both registrations on its owning thread.
    let power = unsafe {
        RegisterPowerSettingNotification(
            HANDLE(hwnd.0),
            &GUID_SESSION_DISPLAY_STATUS,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        )
    }
    .map_err(|source| OverlayError {
        operation: "RegisterPowerSettingNotification",
        source,
    })?;
    // SAFETY: Each successful registration transfers one notification handle.
    Ok(unsafe { windows::core::Owned::new(power) })
}

pub(super) fn notify(message: u32, code: WPARAM, data: LPARAM) {
    if message == WM_POWERBROADCAST && code.0 == PBT_POWERSETTINGCHANGE as usize {
        display(data);
    }
}

fn display(data: LPARAM) {
    let mut packet = Display::default();
    // SAFETY: Windows checks the source range even for a synthetic message. The destination
    // is an initialized 24-byte buffer. The process pseudo-handle is borrowed.
    let copied = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            data.0 as *const _,
            (&raw mut packet).cast(),
            size_of_val(&packet),
            None,
        )
    };
    if copied.is_ok() && packet.length == 4 && packet.id == GUID_SESSION_DISPLAY_STATUS {
        OFF.set(packet.value == 0);
    }
}

// POWERBROADCAST_SETTING with its trailing DWORD payload.
#[repr(C)]
#[derive(Default)]
struct Display {
    id: windows::core::GUID,
    length: u32,
    value: u32,
}
