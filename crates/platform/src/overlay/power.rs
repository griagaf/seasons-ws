//! Session and display notifications on the persistent services window.
use super::OverlayError;
use std::cell::Cell;
use windows::Win32::{
    Foundation::{HANDLE, HWND, LPARAM, WPARAM},
    System::{
        Diagnostics::Debug::ReadProcessMemory,
        Power::{HPOWERNOTIFY, RegisterPowerSettingNotification},
        RemoteDesktop::{
            NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification,
            WTSUnRegisterSessionNotification,
        },
        SystemServices::GUID_SESSION_DISPLAY_STATUS,
        Threading::GetCurrentProcess,
    },
    UI::WindowsAndMessaging::{
        DEVICE_NOTIFY_WINDOW_HANDLE, PBT_POWERSETTINGCHANGE, WM_POWERBROADCAST,
        WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
    },
};

thread_local! {
    static LOCKED: Cell<bool> = const { Cell::new(false) };
    static OFF: Cell<bool> = const { Cell::new(false) };
    static SUBSCRIBED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn sleeping() -> bool {
    LOCKED.get() || OFF.get()
}

pub(super) struct Notifications {
    hwnd: HWND,
    _power: windows::core::Owned<HPOWERNOTIFY>,
}

impl Notifications {
    pub(super) fn new(hwnd: HWND) -> Result<Self, OverlayError> {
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
        let power = unsafe { windows::core::Owned::new(power) };
        subscribe(hwnd)?;
        Ok(Self {
            hwnd,
            _power: power,
        })
    }
}

const SESSION_RETRY: usize = 2;
fn subscribe(hwnd: HWND) -> Result<(), OverlayError> {
    use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
    if SUBSCRIBED.get() {
        return Ok(());
    }
    // SAFETY: The hidden window receives changes for this session only.
    let result = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) };
    if let Err(source) = result {
        // Remote Desktop Services can still be starting during HKCU Run.
        const RPC_INVALID_BINDING: windows::core::HRESULT =
            windows::core::HRESULT::from_components(1, 7, 1702);
        if source.code() == RPC_INVALID_BINDING {
            // SAFETY: The host owns the named timer and remains alive until teardown.
            if unsafe { SetTimer(Some(hwnd), SESSION_RETRY, 5000, None) } != 0 {
                return Ok(());
            }
        }
        return Err(OverlayError {
            operation: "WTSRegisterSessionNotification",
            source,
        });
    }
    SUBSCRIBED.set(true);
    // SAFETY: Only our retry timer is affected. It may never have been needed.
    let _ = unsafe { KillTimer(Some(hwnd), SESSION_RETRY) };
    Ok(())
}

pub(super) fn retry(hwnd: HWND, id: usize) {
    if id == SESSION_RETRY
        && let Err(error) = subscribe(hwnd)
    {
        // SAFETY: Stop a recurring timer after a permanent failure.
        let _ = unsafe {
            windows::Win32::UI::WindowsAndMessaging::KillTimer(Some(hwnd), SESSION_RETRY)
        };
        crate::show_error(&error.to_string());
    }
}

impl Drop for Notifications {
    fn drop(&mut self) {
        // SAFETY: The registration belongs to this live host on the current thread.
        unsafe {
            if SUBSCRIBED.replace(false) {
                let _ = WTSUnRegisterSessionNotification(self.hwnd);
            } else {
                let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(
                    Some(self.hwnd),
                    SESSION_RETRY,
                );
            }
        }
    }
}

pub(super) fn notify(message: u32, code: WPARAM, data: LPARAM) {
    match (message, u32::try_from(code.0)) {
        (WM_WTSSESSION_CHANGE, Ok(WTS_SESSION_LOCK)) => LOCKED.set(true),
        (WM_WTSSESSION_CHANGE, Ok(WTS_SESSION_UNLOCK)) => LOCKED.set(false),
        (WM_POWERBROADCAST, Ok(PBT_POWERSETTINGCHANGE)) => display(data),
        _ => {}
    }
}

fn display(data: LPARAM) {
    let mut packet = Display::default();
    // SAFETY: Windows checks the source range even for a synthetic message. The destination
    // is an initialized 24-byte buffer. The process pseudo-handle is borrowed.
    let copied = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            std::ptr::with_exposed_provenance(data.0.cast_unsigned()),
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

#[test]
fn unlock_does_not_override_dark_display() {
    let mut packet = Display {
        id: GUID_SESSION_DISPLAY_STATUS,
        length: 4,
        value: 0,
    };
    let address = LPARAM((&raw const packet).expose_provenance().cast_signed());
    let session = |key: u32| notify(WM_WTSSESSION_CHANGE, WPARAM(key as usize), LPARAM(0));
    session(WTS_SESSION_LOCK);
    display(address);
    session(WTS_SESSION_UNLOCK);
    assert!(sleeping());
    display(LPARAM(0));
    assert!(sleeping());
    packet.value = 1;
    let address = LPARAM((&raw const packet).expose_provenance().cast_signed());
    display(address);
    assert!(!sleeping());
}
