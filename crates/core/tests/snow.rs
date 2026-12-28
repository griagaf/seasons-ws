//! End-to-end snow checks on deterministic scene snapshots.

use seasons_core::{Effect, Snow, Sprite, World};

#[test]
fn emits_a_thousand_sprites_into_the_callers_buffer() {
    let snow = Snow::new(1920, 1080);
    let mut sprites = Vec::with_capacity(1001);
    let marker = Sprite::default().painted([255; 3], 0.0);
    sprites.push(marker);
    let pointer = sprites.as_ptr();
    sprites.extend_from_slice(snow.flakes());
    assert_eq!(sprites.len(), 1001);
    assert_eq!(sprites[0], marker);
    assert_eq!(sprites.as_ptr(), pointer);
    assert!(
        sprites
            .iter()
            .any(|sprite| sprite.y() < 200.0 && sprite.radii()[0] > 0.0)
    );
    assert!(sprites.iter().any(|sprite| sprite.y() > 880.0));
    assert!(sprites.iter().any(|sprite| sprite.opacity() > 0.45));
}

#[test]
fn snow_falls_in_three_depth_layers_and_wraps_at_the_edges() {
    let world = World::new(240, 160);
    let mut snow = Snow::new(240, 160);
    let mut first = Vec::with_capacity(1000);
    let mut current = Vec::with_capacity(1000);
    first.extend_from_slice(snow.flakes());
    snow.update(seasons_core::FrameInput::new(1.0 / 60.0, None), &world);
    current.extend_from_slice(snow.flakes());
    let pointer = current.as_ptr();
    for upper_y in [20.0, 160.0] {
        assert!(
            first
                .iter()
                .zip(&current)
                .any(|(before, after)| before.y() < upper_y && after.y() > before.y())
        );
    }
    let mut wrapped = false;
    for _ in 0..180 {
        first.clear();
        first.extend_from_slice(&current);
        snow.update(seasons_core::FrameInput::new(1.0 / 60.0, None), &world);
        current.clear();
        current.extend_from_slice(snow.flakes());
        assert!(current.iter().all(|s| s.x() >= -s.radii()[0]
            && s.x() <= 240.0 + s.radii()[0]
            && s.y() >= -s.radii()[1]
            && s.y() <= 160.0 + s.radii()[1]));
        wrapped |= first
            .iter()
            .zip(&current)
            .any(|(before, after)| before.y() > after.y());
    }
    assert!(wrapped);
    assert_eq!(current.as_ptr(), pointer);
}

#[test]
fn invalid_time_steps_do_not_move_snow() {
    let world = World::new(100, 100);
    let mut snow = Snow::new(100, 100);
    let mut expected = Vec::new();
    expected.extend_from_slice(snow.flakes());
    for dt in [f32::NAN, f32::INFINITY, -1.0, 0.0] {
        snow.update(seasons_core::FrameInput::new(dt, None), &world);
    }
    let mut actual = Vec::new();
    actual.extend_from_slice(snow.flakes());
    assert_eq!(actual, expected);
}

#[test]
fn the_nearest_flakes_are_brighter_than_the_distant_layer() {
    let snow = seasons_core::Snow::new(1920, 1080);
    let mut sprites = Vec::new();
    sprites.extend_from_slice(snow.flakes());
    let (layers, _) = sprites.as_chunks::<3>();
    assert_eq!(layers.len(), snow.sprite_count() / 3);
    for layer in layers {
        assert!(layer[0].tint()[0] < layer[1].tint()[0]);
        assert!(layer[1].tint()[0] < layer[2].tint()[0]);
        assert!(layer[0].opacity() < layer[2].opacity());
        assert!(layer[2].opacity() > 0.54);
    }
}

#[test]
fn live_controls_reuse_storage_and_pause_falling() {
    let mut scene = seasons_core::default_scene(1920, 1080);
    scene.frame(0.0, None);
    let storage = scene.sprites().as_ptr();
    let first = scene.sprites()[0];
    assert_eq!(scene.set_param(0, "speed", -1), Some(0));
    for n in [4000, 0, 50, 1000, 4050] {
        let expected = n.min(4000);
        assert_eq!(scene.set_param(0, "count", n), Some(expected));
        scene.frame(0.016, None);
        assert_eq!(scene.sprites().len(), expected.cast_unsigned() as usize);
        if expected > 0 {
            assert_eq!(scene.sprites().as_ptr(), storage);
        }
    }
    assert_eq!(scene.sprites()[0], first);
    assert_eq!(scene.set_param(1, "count", 100), None);
    assert_eq!(scene.set_param(0, "unknown", 0), None);
    assert_eq!(scene.set_param(0, "speed", 299), Some(300));
    scene.frame(0.016, None);
    assert_ne!(scene.sprites()[0], first);
}

#[test]
fn overlay_has_room_for_the_entire_control_range() {
    let mut scene = seasons_core::default_scene(1920, 1080);
    scene.frame(0.0, None);
    assert_eq!(scene.frame_capacity(), 4002);
    scene.overlay([Sprite::default(); 2]);
    let storage = scene.sprites().as_ptr();
    assert_eq!(scene.set_param(0, "count", 4000), Some(4000));
    scene.frame(0.0, None);
    scene.overlay([Sprite::default(); 2]);
    assert_eq!(scene.sprites().len(), 4002);
    assert_eq!(scene.sprites().as_ptr(), storage);
}

#[test]
fn desktop_shares_follow_pixel_area_and_resize_together() {
    use seasons_core::desktop_scenes;
    assert!(desktop_scenes([]).is_empty());
    let mut screens = desktop_scenes([[1920, 1080], [3840, 2160]]);
    for (count, expected) in [(1000, [200, 800]), (4000, [800, 3200]), (0, [0, 0])] {
        for (screen, particles) in screens.iter_mut().zip(expected) {
            assert_eq!(screen.set_param(0, "count", count), Some(count));
            screen.frame(0., None);
            assert_eq!(screen.sprites().len(), particles);
        }
    }
    let mut single = desktop_scenes([[0, 0]]);
    single[0].frame(0., None);
    assert_eq!(single[0].sprites().len(), 1000);
}

#[test]
fn appearance_changes_are_reversible_and_calm_air_still_allows_falling() {
    let mut scene = seasons_core::default_scene(1920, 1080);
    scene.frame(0., None);
    let first = scene.sprites()[0];
    for _ in 0..2 {
        assert_eq!(scene.set_param(0, "size", 200), Some(200));
        assert_eq!(scene.set_param(0, "opacity", 50), Some(50));
        scene.frame(0., None);
        let changed = scene.sprites()[0];
        assert_eq!(
            changed.radii().map(f32::to_bits),
            first.radii().map(|r| (r * 2.).to_bits())
        );
        assert_eq!(
            changed.opacity().to_bits(),
            (first.opacity() * 0.5).to_bits()
        );
    }
    for key in ["size", "opacity", "wind"] {
        assert_eq!(scene.set_param(0, key, 100), Some(100));
    }
    scene.frame(0., None);
    assert_eq!(scene.sprites()[0], first);
    assert_eq!(scene.set_param(0, "wind", 0), Some(0));
    scene.frame(0.016, None);
    assert_eq!(scene.sprites()[0].x().to_bits(), first.x().to_bits());
    assert_ne!(scene.sprites()[0].y().to_bits(), first.y().to_bits());
}
