//! Low frequency shell checks, including borderless games on secondary monitors.
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow},
    UI::{
        Shell::{
            QUERY_USER_NOTIFICATION_STATE, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
            SHQueryUserNotificationState,
        },
        WindowsAndMessaging::GetForegroundWindow,
    },
};

thread_local! {
    static CACHE: Cell<Option<(Instant, bool)>> = const { Cell::new(None) };
}

/// Combines a sticky user pause with optional full-screen and presentation detection.
#[must_use]
pub fn paused(fullscreen: bool) -> bool {
    if super::power::sleeping() {
        return true;
    }
    if super::manually_paused() || !fullscreen {
        return super::manually_paused();
    }
    let now = Instant::now();
    if let Some((deadline, value)) = CACHE.get()
        && now < deadline
    {
        return value;
    }
    let value = quiet();
    CACHE.set(Some((now + Duration::from_millis(250), value)));
    value
}

fn shell_pause(state: QUERY_USER_NOTIFICATION_STATE) -> bool {
    // The full-monitor overlay itself can trigger QUNS_BUSY. Check foreground bounds below.
    matches!(state, QUNS_PRESENTATION_MODE | QUNS_RUNNING_D3D_FULL_SCREEN)
}

fn quiet() -> bool {
    // SAFETY: The shell returns an owned notification state without retaining any data.
    let state = unsafe { SHQueryUserNotificationState() };
    if state.is_ok_and(shell_pause) {
        return true;
    }
    // SAFETY: The foreground handle is borrowed only for immediate metadata queries.
    let window = unsafe { GetForegroundWindow() };
    let Some(rect) = crate::window_visibility::visible_bounds(window) else {
        return false;
    };
    let mut info = MONITORINFO {
        cbSize: u32::try_from(size_of::<MONITORINFO>()).unwrap_or_default(),
        ..Default::default()
    };
    // SAFETY: The monitor may disappear. The output is sized and used only on success.
    unsafe {
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONULL);
        !monitor.is_invalid()
            && GetMonitorInfoW(monitor, &raw mut info).as_bool()
            && covers(rect, info.rcMonitor)
    }
}

fn covers(window: RECT, monitor: RECT) -> bool {
    window.left <= monitor.left
        && window.top <= monitor.top
        && window.right >= monitor.right
        && window.bottom >= monitor.bottom
}

#[test]
fn shell_does_not_pause_its_own_overlay() {
    use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_BUSY};
    for state in [QUNS_BUSY, QUNS_ACCEPTS_NOTIFICATIONS] {
        assert!(!shell_pause(state));
    }
    assert!(shell_pause(QUNS_PRESENTATION_MODE));
    assert!(shell_pause(QUNS_RUNNING_D3D_FULL_SCREEN));
}

#[test]
fn taskbar_gap_distinguishes_maximized_from_fullscreen() {
    let monitor = RECT {
        left: -1920,
        top: -120,
        right: 0,
        bottom: 960,
    };
    assert!(covers(monitor, monitor));
    let maximized = RECT {
        bottom: 920,
        ..monitor
    };
    assert!(!covers(maximized, monitor));
}
