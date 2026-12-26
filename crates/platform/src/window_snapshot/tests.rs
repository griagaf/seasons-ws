use windows::Win32::Foundation::{HWND, RECT};

use super::relative_bounds;

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn bounds_use_local_coordinates_without_clipping_occluder() {
    let owner = HWND(0x1234usize as _);
    let bounds = relative_bounds(owner, rect(-30, -70, 150, 0), rect(-100, -50, 100, 70))
        .expect("overlap with the monitor");
    assert_eq!((bounds.id, bounds.left, bounds.top), (0x1234, 70, -20));
    assert_eq!((bounds.right, bounds.bottom), (250, 50));
}

#[test]
fn rejects_empty_and_touching_rectangles() {
    let monitor = rect(-100, -50, 100, 70);
    for bounds in [
        rect(0, 0, 0, 5),
        rect(100, 0, 110, 5),
        rect(0, -60, 20, -50),
        rect(-150, 0, -100, 25),
        rect(10, 70, 25, 100),
        rect(10, 25, 100, 25),
    ] {
        assert!(relative_bounds(HWND::default(), bounds, monitor).is_none());
    }
}
