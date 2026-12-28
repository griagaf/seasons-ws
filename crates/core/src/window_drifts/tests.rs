//! Exact boundary, continuity and conservation checks on deterministic fixtures.

// A one-bit seam or a changed impulse on identical inputs is a regression here.
#![allow(clippy::float_cmp)]

use std::time::Duration;

use crate::{Rect, Window, WindowDrifts};

use super::MAX_SPILLS;

fn window(left: i32, width: i32) -> Window {
    Window {
        id: 1,
        corner: 0,
        bounds: Rect {
            left,
            top: 50,
            right: left + width,
            bottom: 100,
        },
    }
}

fn sync(scene: &mut WindowDrifts, windows: &[Window], ms: u64) {
    scene
        .world
        .sync_at(windows.iter().copied(), Duration::from_millis(ms));
    scene.drifts.sync(&scene.world);
}

fn loaded(width: i32) -> WindowDrifts {
    let mut scene = WindowDrifts::new(1000, 200);
    scene.sync(&[window(50, width)]);
    for x in (50..50 + width).step_by(6) {
        let center = crate::pixels::Pixels::px(x) + 3.0;
        assert!(scene.settle([center, 49.0], [center, 51.0]));
    }
    sync(&mut scene, &[window(60, width)], 20);
    assert!(scene.drifts.spills.is_empty());
    scene
}

#[test]
fn sweep_carves_only_the_uncovered_part_of_the_track() {
    let mut scene = loaded(30);
    // Cover just one pixel of the cell whose center is at 75.
    let mut cover = window(72, 1);
    cover.id = 2;
    cover.bounds.top = 40;
    sync(&mut scene, &[cover, window(60, 30)], 30);
    let velocity = [-100.0, 0.0];
    let track = |[x, _]: [f32; 2]| (69.0..=81.0).contains(&x);
    scene.drifts.sweep(&scene.world, velocity, track);
    scene.drifts.sweep(&scene.world, velocity, track);
    assert_eq!(
        scene.drifts.profiles[1].drift.heights(),
        &[1.6, 0.0, 1.6, 0.0, 1.6]
    );
    assert_eq!(scene.drifts.spills.len(), 2);
    assert!(scene.drifts.spills.iter().all(|p| p.velocity == velocity));
}

#[test]
fn sweep_and_shake_share_the_same_reserved_slots() {
    let mut scene = loaded(360);
    let buffer = scene.drifts.spills.as_ptr();
    sync(&mut scene, &[window(50, 360)], 40);
    assert_eq!(scene.drifts.spills.len(), 60);
    scene.drifts.sweep(&scene.world, [100.0, 0.0], |_| true);
    assert_eq!(scene.drifts.spills.len(), MAX_SPILLS);
    assert_eq!(scene.drifts.spills.as_ptr(), buffer);
    let cells = scene.drifts.profiles[0].drift.heights();
    assert_eq!(cells.iter().filter(|&&h| h == 0.0).count(), 4);
    assert_eq!(cells.iter().filter(|&&h| h == 1.2).count(), 56);
    scene.drifts.sweep(&scene.world, [100.0, 0.0], |_| true);
    assert_eq!(scene.drifts.spills.len(), MAX_SPILLS);
    assert_eq!(scene.drifts.spills.as_ptr(), buffer);
}

#[test]
fn swept_snow_skips_its_source_on_the_way_down() {
    let mut scene = loaded(60);
    let mut lower = window(0, 200);
    lower.id = 2;
    lower.bounds.top = 80;
    scene.sync(&[lower, window(60, 60)]);
    let mut spill = super::Spill::falling([65.0, 49.0], 1.6);
    spill.landing = Some(super::Landing { ignore: Some(1) });
    scene.drifts.spills.push(spill);
    for _ in 0..10 {
        scene.drifts.smooth(&scene.world, 0.05);
    }
    assert!(scene.drifts.spills.is_empty());
    let total = |i: usize| scene.drifts.profiles[i].drift.heights().iter().sum::<f32>();
    assert!((total(0) - 1.6).abs() < 0.001);
    assert!((total(1) - 16.0).abs() < 0.001);
}

#[test]
fn reversal_sheds_only_exposed_cells_and_launches_in_the_new_direction() {
    let mut scene = loaded(18);
    let mut cover = window(56, 6);
    cover.id = 2;
    cover.bounds.top = 40;
    sync(&mut scene, &[cover, window(50, 18)], 40);
    assert_eq!(scene.drifts.profiles[1].drift.heights(), &[1.2, 1.6, 1.2]);
    let particles = &scene.drifts.spills;
    assert_eq!(particles.len(), 2);
    assert_eq!([particles[0].sprite.x, particles[1].sprite.x], [53.0, 65.0]);
    assert!(
        particles
            .iter()
            .all(|p| p.velocity[0] == -150.0 && p.velocity[1] < 0.0)
    );

    scene.drifts.smooth(&scene.world, 0.02);
    assert_eq!(scene.drifts.spills[0].sprite.x, 50.0);
    for _ in 0..16 {
        scene.drifts.smooth(&scene.world, 0.05);
    }
    assert!(scene.drifts.spills.is_empty());
}

#[test]
fn bursts_span_the_edge_and_stop_removing_snow_when_full() {
    let mut scene = loaded(900);
    sync(&mut scene, &[window(50, 900)], 40);
    let particles = &scene.drifts.spills;
    assert_eq!(particles.len(), MAX_SPILLS);
    assert!(particles[0].sprite.x < 70.0 && particles[MAX_SPILLS - 1].sprite.x > 930.0);
    let heights = scene.drifts.profiles[0].drift.heights().to_vec();
    assert_eq!(heights.iter().filter(|&&h| h == 1.2).count(), MAX_SPILLS);
    sync(&mut scene, &[window(60, 900)], 60);
    assert_eq!(scene.drifts.profiles[0].drift.heights(), heights);
    assert_eq!(scene.drifts.spills.len(), MAX_SPILLS);
}

#[test]
fn losing_the_support_starts_one_fall_from_the_last_visible_cells() {
    let mut scene = loaded(18);
    let mut cover = window(66, 6);
    cover.id = 2;
    cover.bounds.top = 40;
    scene.sync(&[cover, window(60, 18)]);
    assert!(scene.drifts.spills.is_empty());
    scene.sync(&[cover]);
    scene.sync(&[]);
    let mut sprites = Vec::new();
    scene.emit(&mut sprites);
    assert_eq!(sprites.len(), 2);
    assert_eq!([sprites[0].x, sprites[1].x], [63.0, 75.0]);
    assert!(sprites.iter().all(|s| s.y < 50.0));
    scene.drifts.smooth(&scene.world, 0.1);
    assert!(scene.drifts.spills.iter().all(|p| p.sprite.y > 50.0));
}

#[test]
fn dislodged_snow_lands_on_the_first_visible_window_below() {
    let mut scene = loaded(60);
    let mut near = window(30, 180);
    near.id = 2;
    near.bounds.top = 75;
    let mut far = window(30, 180);
    far.id = 3;
    far.bounds.top = 90;
    scene.sync(&[far, near]);
    assert_eq!(scene.drifts.spills.len(), 10);
    for _ in 0..10 {
        scene.drifts.smooth(&scene.world, 0.05);
    }
    assert!(scene.drifts.spills.is_empty());
    assert!(
        scene.drifts.profiles[0]
            .drift
            .heights()
            .iter()
            .all(|&h| h == 0.0)
    );
    let snow: f32 = scene.drifts.profiles[1].drift.heights().iter().sum();
    assert!((snow - 16.0).abs() < 0.001);
}

#[test]
fn closing_a_wide_window_reuses_the_buffer_and_releases_slots_below_the_screen() {
    let mut scene = loaded(900);
    let buffer = scene.drifts.spills.as_ptr();
    scene.sync(&[]);
    let particles = &scene.drifts.spills;
    assert_eq!(particles.as_ptr(), buffer);
    assert_eq!(particles.len(), MAX_SPILLS);
    assert!(particles[0].sprite.x < 80.0 && particles[MAX_SPILLS - 1].sprite.x > 940.0);
    for _ in 0..16 {
        scene.drifts.smooth(&scene.world, 0.05);
    }
    assert!(scene.drifts.spills.is_empty());
}

#[test]
fn hidden_or_offscreen_support_does_not_drop_snow() {
    let mut scene = loaded(60);
    let mut cover = window(50, 100);
    cover.id = 2;
    cover.bounds.top = 30;
    scene.sync(&[cover, window(60, 60)]);
    scene.sync(&[cover]);
    assert!(scene.drifts.spills.is_empty());

    let mut scene = loaded(60);
    let mut above = window(60, 60);
    above.bounds.top = -10;
    scene.sync(&[above]);
    assert!(scene.drifts.spills.is_empty());
}
