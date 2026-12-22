use super::clip_top;
use windows::Win32::Foundation::RECT;

fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn clips_and_translates_the_visible_top_edge() {
    let monitor = rect(-800, -600, 0, 0);
    assert_eq!(
        clip_top(rect(-950, -570, 40, -300), monitor),
        Some([0, 800, 30])
    );
    assert_eq!(
        clip_top(rect(-752, -600, -640, -450), monitor),
        Some([48, 160, 0])
    );
}

#[test]
fn rejects_empty_or_off_screen_edges() {
    let monitor = rect(0, 0, 800, 600);
    for window in [
        rect(10, -1, 200, 400),
        rect(20, 600, 200, 700),
        rect(-100, 25, 0, 100),
        rect(800, 25, 900, 100),
        rect(100, 25, 100, 100),
        rect(100, 25, 200, 25),
    ] {
        assert_eq!(clip_top(window, monitor), None, "{window:?}");
    }
}
