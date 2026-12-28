//! End-to-end density checks on deterministic scene snapshots.

use seasons_core::{Effect, Rect, Snow, Window, World};
use std::time::Duration;

#[test]
fn center_keeps_snow_during_and_after_a_wide_window() {
    let mut snow = Snow::new(1920, 1080);
    let mut scene = World::new(1920, 1080);
    scene.sync_at(
        [Window::new(1, Rect::new(320, 100, 1600, 1000), 0)],
        Duration::ZERO,
    );
    snow.on_windows(&scene);
    let mut sprites = Vec::with_capacity(snow.sprite_count());
    for frame in 1..=2400 {
        Effect::update(&mut snow, seasons_core::FrameInput::new(0.05, None), &scene);
        if frame == 1800 {
            scene.sync_at([], Duration::ZERO);
        }
        if ![600, 1800, 1820, 2000, 2400].contains(&frame) {
            continue;
        }
        sprites.clear();
        sprites.extend_from_slice(snow.flakes());
        let mut counts = [0; 3];
        for flake in sprites.iter().filter(|s| s.y() > 200.0) {
            let column = usize::from(flake.x() >= 640.0) + usize::from(flake.x() >= 1280.0);
            counts[column] += 1;
        }
        assert!(
            counts.iter().all(|n| (175..=360).contains(n)),
            "frame {frame}: {counts:?}"
        );
    }
}
