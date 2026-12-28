// The expected flake position is copied or reset to exactly minus its radius.
#![allow(clippy::float_cmp)]

//! End-to-end settling checks on deterministic scene snapshots.

use seasons_core::{Effect, Rect, Snow, Window, World};
use std::time::Duration;

fn frame(left: i32, right: i32, top: i32) -> World {
    let mut world = World::new(120, 90);
    world.sync_at(
        [Window::new(1, Rect::new(left, top, right, 80), 0)],
        Duration::ZERO,
    );
    world
}

#[test]
fn crossing_flakes_feed_the_drift_and_respawn_above_the_screen() {
    let mut snow = Snow::new(120, 90);
    let mut falling = Snow::new(120, 90);
    let edge_y = 45.0;
    let world = frame(30, 90, 45);
    snow.on_windows(&world);

    let (mut before, mut after, mut expected) = (Vec::new(), Vec::new(), Vec::new());
    before.extend_from_slice(snow.flakes());
    falling.update(
        seasons_core::FrameInput::new(0.05, None),
        &World::new(120, 90),
    );
    expected.extend_from_slice(falling.flakes());
    Effect::update(&mut snow, seasons_core::FrameInput::new(0.05, None), &world);
    after.extend_from_slice(snow.flakes());

    let mut landed = 0;
    for (i, ((start, falling), actual)) in before.iter().zip(&expected).zip(&after).enumerate() {
        let bottom = start.y() + start.radii()[1];
        let next_bottom = falling.y() + falling.radii()[1];
        if i < 250 && bottom < edge_y && next_bottom >= edge_y {
            let fraction = (edge_y - bottom) / (next_bottom - bottom);
            let x = start.x() + (falling.x() - start.x()) * fraction;
            if (30.0..90.0).contains(&x) {
                assert_eq!(actual.y(), -actual.radii()[1]);
                landed += 1;
                continue;
            }
        }
        assert_eq!(actual, falling);
    }
    assert!(landed > 0);
    let scene = snow.sprites();
    assert!(scene.iter().any(|s| s.profile().is_some()));
}

#[test]
fn full_width_top_edge_collects_visible_snow_without_stopping_fall_below_it() {
    let mut snow = Snow::new(120, 90);
    let world = frame(0, 120, 0);
    snow.on_windows(&world);
    for _ in 0..400 {
        Effect::update(&mut snow, seasons_core::FrameInput::new(0.05, None), &world);
    }

    let mut sprites = snow.sprites().to_vec();
    sprites.retain(|s| s.profile().is_some());
    assert!(sprites.iter().any(|sprite| sprite.y() > 2.0));
    assert!(
        sprites
            .iter()
            .all(|sprite| sprite.y() - sprite.radii()[1] >= 0.0)
    );
    sprites.clear();
    sprites.extend_from_slice(snow.flakes());
    assert!(sprites.iter().filter(|sprite| sprite.y() > 20.0).count() > 500);
}
