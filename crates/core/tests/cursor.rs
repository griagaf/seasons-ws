// Fixture failures require the test-specific reason from expect.
#![allow(clippy::expect_used)]
// Screen transforms and path endpoints originate from exact integer samples.
#![allow(clippy::float_cmp)]

//! End-to-end cursor checks on deterministic scene snapshots.

use seasons_core::{Cursor, CursorPath};

fn sweep(fps: u16) -> f32 {
    let dt = 1.0 / f32::from(fps);
    let mut scene = seasons_core::default_scene(1920, 1080);

    scene.frame(0.0, None);
    let (index, flake) = scene
        .sprites()
        .iter()
        .enumerate()
        .find(|(_, s)| {
            s.radii()[0] > 2.5 && (s.x() - 960.0).abs() < 150.0 && (s.y() - 540.0).abs() < 150.0
        })
        .expect("large flake near the center");
    let origin = *flake;
    let target = |i: u16| [origin.x() - 300.0 + 1800.0 * f32::from(i) * dt, origin.y()];
    let mut calm = seasons_core::default_scene(1920, 1080);

    for i in 0..fps / 3 {
        let path = CursorPath::new(target(i), target(i + 1)).expect("finite path");
        scene.frame(dt, Some(path));
        calm.frame(dt, None);
    }
    let offset = scene.sprites()[index].x() - calm.sprites()[index].x();
    assert!(offset > 10.0);
    for _ in 0..fps / 2 {
        scene.frame(dt, None);
        calm.frame(dt, None);
    }
    let settled = scene.sprites()[index].x() - calm.sprites()[index].x();
    assert!(settled > offset);
    scene.frame(dt, None);
    calm.frame(dt, None);
    assert!((scene.sprites()[index].x() - calm.sprites()[index].x() - settled).abs() < 0.001);
    settled
}

#[test]
fn resuming_does_not_dump_the_remaining_push_into_one_frame() {
    let mut scene = seasons_core::default_scene(1920, 1080);

    let path = CursorPath::new([0.0, 540.0], [1920.0, 540.0]).expect("finite path");
    scene.frame(0.016, Some(path));
    let previous = scene.sprites().to_vec();
    scene.frame(0.25, None);
    let (before, after) = previous
        .iter()
        .zip(scene.sprites())
        .find(|(s, _)| (s.x() - 960.0).abs() < 500.0 && (s.y() - 540.0).abs() < 50.0)
        .expect("flake in the swipe");
    assert!((after.x() - before.x()).abs() < 0.1);
}

#[test]
fn same_swipe_at_30_and_60_fps() {
    let slow = sweep(30);
    let fast = sweep(60);
    assert!((slow - fast).abs() < 1.0, "{slow} vs {fast}");
}

#[test]
fn seam_keeps_both_endpoints_in_physical_pixels() {
    let mut cursor = Cursor::default();
    let dt = 1.0 / 60.0;
    assert_eq!(cursor.sample(Some([-40, 100]), dt), None);
    let path = cursor.sample(Some([60, 120]), dt).expect("crossing");
    let left = path.relative_to([-2560, -360]);
    let right = path.relative_to([0, 0]);
    assert_eq!(left.from(), [2520.0, 460.0]);
    assert_eq!(left.to(), [2620.0, 480.0]);
    assert_eq!(right.from(), [-40.0, 100.0]);
    assert_eq!(right.to(), [60.0, 120.0]);
}

#[test]
fn gaps_and_missing_positions_break_the_path() {
    let mut cursor = Cursor::default();
    for gap in [0.0, -0.01, f32::NAN, 0.101, 0.25] {
        cursor.sample(Some([1, 2]), 0.02);
        assert_eq!(cursor.sample(Some([500, 60]), gap), None);
        let next = cursor.sample(Some([501, 60]), 0.02).expect("resumed");
        assert_eq!(next.from(), [500.0, 60.0]);
        assert_eq!(cursor.sample(Some([501, 60]), 0.02), None);
        assert_eq!(cursor.sample(None, 0.02), None);
        assert_eq!(cursor.sample(Some([90, 90]), 0.02), None);
    }
}
