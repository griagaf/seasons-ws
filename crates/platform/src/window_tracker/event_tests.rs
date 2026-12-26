use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_FOREGROUND, OBJID_CLIENT, OBJID_WINDOW,
};

use super::affects_snapshot;

#[test]
fn distinguishes_window_events_from_client_and_child_events() {
    assert!(affects_snapshot(
        EVENT_OBJECT_LOCATIONCHANGE,
        OBJID_WINDOW.0,
        0
    ));
    assert!(!affects_snapshot(
        EVENT_OBJECT_LOCATIONCHANGE,
        OBJID_CLIENT.0,
        0
    ));
    assert!(!affects_snapshot(
        EVENT_OBJECT_LOCATIONCHANGE,
        OBJID_WINDOW.0,
        1
    ));
    assert!(affects_snapshot(EVENT_SYSTEM_FOREGROUND, OBJID_CLIENT.0, 0));
}
