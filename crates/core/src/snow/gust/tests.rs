// Tangency, reversal and full release must produce identical samples.
#![allow(clippy::float_cmp)]

use super::{CursorPath, Gust, Sprite};

fn push(from: [f32; 2], to: [f32; 2], radius: f32) -> [f32; 2] {
    let flake = Sprite {
        radii: [radius; 2],
        ..Sprite::default()
    };
    let mut pending = [0.0; 2];
    if let Some(gust) = Gust::new(CursorPath { from, to }) {
        pending = gust.pushed(&flake, pending);
    }
    pending
}

#[test]
fn sweep_threshold_uses_frame_time_and_a_narrow_finite_path() {
    let path = crate::CursorPath {
        from: [30.0, 40.0],
        to: [0.0, 0.0],
    };
    let gust = super::Gust::new(path).expect("diagonal");
    assert!(gust.sweep_velocity(0.06).is_none());
    let [vx, vy] = gust.sweep_velocity(0.05).expect("fast stroke");
    assert!((vx + 60.0).abs() < 0.001);
    assert!((vy + 80.0).abs() < 0.001);
    assert!(gust.touches([15.0, 20.0]));
    assert!(gust.touches([19.0, 17.0]));
    assert!(!gust.touches([20.0, 16.0]));
    assert!(!gust.touches([-6.0, -8.0]));
    assert!(!gust.touches([36.0, 48.0]));
}

#[test]
fn fast_sweep_reaches_the_middle_and_only_fades_outward() {
    let sweep = |y| push([-500.0, y], [500.0, y], 1.0);
    let [center, vertical] = sweep(0.0);
    assert_eq!(vertical, 0.0);
    assert!(center > sweep(60.0)[0]);
    assert!(sweep(60.0)[0] > sweep(119.0)[0]);
    assert!(sweep(119.0)[0] > 0.0);
    assert_eq!(sweep(120.0), [0.0; 2]);
    assert_eq!(sweep(-200.0), [0.0; 2]);
    assert_eq!(push([121.0, 0.0], [300.0, 0.0], 2.0), [0.0; 2]);
    assert_eq!(push([0.0; 2], [0.0; 2], 2.0), [0.0; 2]);
}

#[test]
fn size_direction_and_splitting_a_diagonal_sweep() {
    let start = [250.0, -250.0];
    let end = [-250.0, 250.0];
    let large = push(start, end, 2.7);
    let small = push(start, end, 1.1);
    assert!(large[0] < small[0] && small[0] < 0.0);
    assert!(large[1] > small[1] && small[1] > 0.0);
    let half = push(start, [0.0; 2], 2.7);
    assert!((large[0] - half[0] * 2.0).abs() < 0.0001);
    assert!((large[1] - half[1] * 2.0).abs() < 0.0001);
    assert_eq!(push(end, start, 2.7), large.map(|v| -v));
}

#[test]
fn rest_releases_the_same_distance_in_half_a_second() {
    for fps in [30_u16, 60] {
        let release = 1.0 - (-12.0_f32 / f32::from(fps)).exp();
        let mut pending = [62.0, -31.0];
        let mut distance = [0.0; 2];
        for _ in 0..fps / 2 {
            let (step, left) = super::drift(pending, release);
            pending = left;
            distance[0] += step[0];
            distance[1] += step[1];
        }
        assert_eq!(pending, [0.0; 2]);
        assert_eq!(super::drift(pending, release).0, [0.0; 2]);
        assert!((distance[0] - 62.0).abs() < 0.001);
        assert!((distance[1] + 31.0).abs() < 0.001);
    }
}
