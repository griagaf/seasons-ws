// Clipping must preserve the original cells exactly.
#![allow(clippy::float_cmp)]

use crate::{Effect, Rect, Snow, Window, WindowDrifts, World};

#[test]
fn loose_snow_falls_outward_then_fades_away() {
    let mut scene = WindowDrifts::new(120, 100_000);
    scene.sync(&[window(1, [10, 15, 110, 40])]);
    for _ in 0..20 {
        scene.settle([11.0, 14.0], [11.0, 16.0]);
        scene.settle([109.0, 14.0], [109.0, 16.0]);
    }
    let particles = |scene: &WindowDrifts| {
        let mut sprites = Vec::new();
        scene.emit(&mut sprites);
        sprites.retain(|s| s.profile().is_none());
        sprites
    };

    let initial = particles(&scene);
    assert!(initial.len() >= 2);
    for dt in [0.0, -0.1, f32::NAN] {
        scene.drifts.smooth(&scene.world, dt);
        assert_eq!(particles(&scene), initial);
    }
    scene.drifts.smooth(&scene.world, 0.05);
    let falling = particles(&scene);
    for (before, after) in initial.iter().zip(falling) {
        assert!(after.y > before.y && after.opacity < before.opacity);
        if before.x < 10.0 {
            assert!(after.x < before.x);
        } else {
            assert!(before.x > 110.0 && after.x > before.x);
        }
    }
    for _ in 0..20 {
        scene.drifts.smooth(&scene.world, 0.05);
    }
    assert_eq!(particles(&scene), []);
}

fn spills(windows: &[Window], x: f32) -> Vec<f32> {
    let mut scene = WindowDrifts::new(120, 60);
    scene.sync(windows);
    for _ in 0..20 {
        scene.settle([x, 14.0], [x, 16.0]);
    }
    let mut sprites = Vec::new();
    scene.emit(&mut sprites);
    sprites
        .iter()
        .filter(|s| s.profile().is_none())
        .map(|s| s.x)
        .collect()
}

#[test]
fn only_exposed_physical_ends_shed_excess_snow() {
    let back = window(1, [10, 15, 110, 40]);
    let narrow_cover = window(2, [13, 5, 15, 40]);
    assert_eq!(spills(&[narrow_cover, back], 15.5), []);
    assert!(spills(&[back], 11.0).iter().any(|&x| x < 10.0));
    assert!(spills(&[back], 109.0).iter().any(|&x| x >= 110.0));
    assert_eq!(spills(&[back], 60.0), []);
    let spanning = window(1, [-30, 15, 150, 40]);
    for x in [1.0, 119.0] {
        assert_eq!(spills(&[spanning], x), []);
    }
    for right in [10, 11, 50] {
        let front = window(2, [0, 5, right, 40]);
        assert_eq!(
            spills(&[front, back], crate::pixels::Pixels::px(right) + 0.5),
            []
        );
    }
}

fn filled(window: Window) -> WindowDrifts {
    let mut scene = WindowDrifts::new(120, 60);
    scene.sync(&[window]);
    for x in (0..120).cycle().take(1200) {
        scene.settle(
            [crate::pixels::Pixels::px(x), 14.0],
            [crate::pixels::Pixels::px(x), 16.0],
        );
    }
    scene
}

#[test]
fn rounded_support_tapers_on_both_sides_including_a_partial_cell() {
    let mut source = window(1, [5, 15, 115, 40]);
    let mut straight = Vec::new();
    filled(source).emit(&mut straight);
    straight.retain(|s| s.profile().is_some());
    assert!(
        straight
            .iter()
            .all(|s| s.profile().expect("profile")[0] > 5.0)
    );
    source.corner = 8;
    let mut rounded = Vec::new();
    filled(source).emit(&mut rounded);
    rounded.retain(|s| s.profile().is_some());
    let crest: Vec<_> = rounded
        .iter()
        .map(|s| s.profile().expect("profile"))
        .collect();
    assert_eq!(rounded[0].x - rounded[0].radii[0], 13.0);
    let last = rounded.last().expect("right corner");
    assert_eq!(last.x + last.radii[0], 107.0);
    assert!(crest[0][0] == 0.0 && crest[0][1] > 0.0 && crest[0][1] < crest[1][1]);
    let [prev, end] = crest.last_chunk().expect("two cells");
    assert!(end[1] == 0.0 && end[0] > 0.0 && end[0] < prev[0]);
}

#[test]
fn screen_and_occluder_clip_without_tapering_snow() {
    let mut back = window(1, [-45, 15, 160, 40]);
    back.corner = 8;
    let mut scene = filled(back);
    let mut full = Vec::new();
    scene.emit(&mut full);
    scene.sync(&[window(2, [41, 5, 83, 40]), back]);
    let mut cut = Vec::new();
    scene.emit(&mut cut);
    assert_ne!(cut, []);
    for cell in cut {
        assert!(cell.x + cell.radii[0] <= 41.0 || cell.x - cell.radii[0] >= 83.0);
        assert!(cell.profile().expect("profile").iter().all(|&h| h > 5.0));
    }
    scene.sync(&[back]);
    let mut restored = Vec::new();
    scene.emit(&mut restored);
    assert_eq!(restored, full);
}

fn window(id: usize, [left, top, right, bottom]: [i32; 4]) -> Window {
    Window {
        id,
        corner: 0,
        bounds: Rect {
            left,
            top,
            right,
            bottom,
        },
    }
}

#[test]
fn rounded_support_ends_at_physical_corners_only() {
    let mut source = window(1, [-20, 10, 90, 40]);
    source.corner = 8;
    assert_eq!(source.support(), -12..82);
    let mut visible = crate::window::Spans::default();
    visible.update(source, [100, 60], &[]);
    assert_eq!(visible.as_slice(), std::slice::from_ref(&(0..82)));
    for width in [15, 16, 17] {
        source.bounds.left = 5;
        source.bounds.right = 5 + width;
        visible.update(source, [100, 60], &[]);
        assert_eq!(visible.as_slice().is_empty(), width <= 16);
    }
}

#[test]
fn front_windows_cut_the_edge_even_when_their_tops_are_offscreen() {
    let source = window(1, [-5, 10, 110, 30]);
    let front = [window(2, [10, -20, 40, 25]), window(3, [25, 4, 45, 11])];
    let mut visible = crate::window::Spans::default();
    visible.update(source, [100, 60], &front);
    assert_eq!(visible.as_slice(), [0..10, 45..100]);
}

#[test]
fn only_rectangles_intersecting_the_top_row_can_hide_it() {
    let source = window(1, [5, 15, 50, 30]);
    let above = window(2, [0, 0, 60, 15]);
    let below = window(3, [0, 16, 60, 35]);
    let covering = window(4, [0, 15, 60, 35]);
    let mut visible = crate::window::Spans::default();
    visible.update(source, [100, 60], &[above, below]);
    assert_eq!(visible.as_slice(), std::slice::from_ref(&(5..50)));
    visible.update(source, [100, 60], &[covering]);
    assert_eq!(visible.as_slice(), []);
}

#[test]
fn resizing_and_raising_another_window_preserves_uncovered_snow() {
    let mut scene = WindowDrifts::new(200, 120);
    let fixed = window(1, [10, 50, 90, 100]);
    let other = window(2, [120, 10, 160, 80]);
    scene.sync(&[fixed, other]);
    assert!(scene.settle([40.0, 49.0], [40.0, 51.0]));
    let mut before = Vec::new();
    scene.emit(&mut before);
    assert_ne!(before, []);

    for left in [110, 100, 95, 105, 120] {
        scene.sync(&[window(2, [left, 10, 160, 80]), fixed]);
        let mut after = Vec::new();
        scene.emit(&mut after);
        assert_eq!(after, before);
    }
}

#[test]
fn covered_snow_stays_hidden_and_returns_when_revealed() {
    let back = window(1, [5, 15, 50, 30]);
    let front = window(2, [10, -5, 25, 30]);
    let mut scene = WindowDrifts::new(100, 60);
    scene.sync(&[back]);
    assert!(scene.settle([16.0, 14.0], [16.0, 16.0]));
    let mut before = Vec::new();
    scene.emit(&mut before);
    assert_ne!(before, []);

    scene.sync(&[front, back]);
    assert!(!scene.settle([16.0, 14.0], [16.0, 16.0]));
    let mut after = Vec::new();
    scene.emit(&mut after);
    assert_eq!(after, []);

    scene.sync(&[back, front]);
    scene.emit(&mut after);
    assert_eq!(before, after);
}

#[test]
fn a_flake_hits_the_first_edge_along_its_path() {
    let front = window(1, [5, 12, 50, 30]);
    let back = window(2, [5, 10, 50, 30]);
    let mut scene = WindowDrifts::new(100, 60);
    scene.sync(&[front, back]);
    assert!(scene.settle([16.0, 9.0], [16.0, 13.0]));
    let mut sprites = Vec::new();
    scene.emit(&mut sprites);
    assert_eq!(sprites.len(), 1);
    assert!(sprites[0].y < 10.0);
}

#[test]
fn snowfall_collects_on_front_and_exposed_background_edges() {
    let front = window(1, [30, 35, 70, 75]);
    let back = window(2, [10, 52, 110, 82]);
    let mut scene = World::new(120, 90);
    scene.sync_at([front, back], std::time::Duration::ZERO);
    let mut snow = Snow::new(120, 90);
    snow.on_windows(&scene);
    for _ in 0..200 {
        Effect::update(&mut snow, crate::FrameInput::new(0.05, None), &scene);
    }

    let mut sprites = Vec::new();
    sprites.extend_from_slice(snow.sprites());
    sprites.retain(|s| s.profile().is_some());
    assert!(sprites.iter().any(|sprite| sprite.y < 36.0));
    let mut background = sprites.iter().filter(|sprite| sprite.y > 36.0);
    assert!(background.clone().any(|sprite| sprite.x < 30.0));
    assert!(background.clone().any(|sprite| sprite.x > 70.0));
    assert!(background.all(|sprite| {
        sprite.x + sprite.radii[0] <= 30.0 || sprite.x - sprite.radii[0] >= 70.0
    }));
}
