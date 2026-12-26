use windows::Win32::Foundation::RECT;

use super::{WindowBounds, relative_bounds};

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
    let bounds = relative_bounds(window(rect(-30, -70, 150, 0)), rect(-100, -50, 100, 70))
        .expect("overlap with the monitor");
    assert_eq!((bounds.id, bounds.left, bounds.top), (0x1234, 70, -20));
    assert_eq!((bounds.right, bounds.bottom), (250, 50));
    assert_eq!(bounds.corner, 8);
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
        assert!(relative_bounds(window(bounds), monitor).is_none());
    }
}

fn window(r: RECT) -> WindowBounds {
    WindowBounds {
        id: 0x1234,
        corner: 8,
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}

#[test]
fn spanning_edge_meets_at_seam_above_and_left_of_primary() {
    let edge = window(rect(-320, -100, 440, 300));
    let left = relative_bounds(edge, rect(-1920, -180, 0, 900)).expect("left screen");
    let right = relative_bounds(edge, rect(0, -540, 2560, 900)).expect("right screen");
    assert_eq!((left.left, left.top, left.right), (1600, 80, 2360));
    assert_eq!((right.left, right.top, right.right), (-320, 440, 440));
    assert_eq!(left.id, right.id);
}
