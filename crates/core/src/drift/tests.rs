//! Exact boundary, continuity and conservation checks on deterministic fixtures.

// A one-bit seam or a changed impulse on identical inputs is a regression here.
#![allow(clippy::float_cmp)]

use crate::SnowProfile;

#[test]
fn saturated_crest_is_continuous_varied_and_stable_under_clipping() {
    let mut drift = SnowProfile::new(240);
    drift.set_edge(0..240, 10);
    for x in (0..240).step_by(6).cycle().take(400) {
        assert!(drift.deposit(crate::pixels::Pixels::px(x)));
    }
    let full = crate::SpriteBuffer::default();
    let full = drift.emit(full);
    let full = full.into_vec();
    let repeated = crate::SpriteBuffer::default();
    let repeated = drift.emit(repeated);
    let repeated = repeated.into_vec();
    assert_eq!(full, repeated);
    let heights: Vec<_> = full
        .iter()
        .map(|s| s.profile().expect("bank profile"))
        .collect();
    assert!(heights.windows(2).all(|pair| pair[0][1] == pair[1][0]));
    assert!(heights.iter().flatten().all(|&h| h > 0.0 && h <= 14.0));
    let mut distinct: Vec<_> = heights.iter().map(|pair| pair[0]).collect();
    distinct.sort_by(f32::total_cmp);
    distinct.dedup();
    assert!(distinct.len() > 3);
    for (sprite, [left, right]) in full.iter().zip(heights) {
        let x = i32::try_from(crate::pixels::column(sprite.x)).expect("within screen");
        let clipped = crate::SpriteBuffer::default();
        let clipped = drift.emit_segment(x..x + 3, clipped);
        let clipped = clipped.into_vec();
        let [middle, end] = clipped[0].profile().expect("bank profile");
        assert!((middle - left.midpoint(right)).abs() < 0.0001 && end == right);
    }
    drift.set_edge(0..240, 0);
    let top = crate::SpriteBuffer::default();
    let top = drift.emit(top);
    let top = top.into_vec();
    assert!(top.iter().all(crate::Sprite::inverted));
    assert!(full.iter().all(|s| !s.inverted()));
    assert!(top.iter().all(|s| s.y - s.radii[1] == 0.0));
    let crest: Vec<_> = top
        .iter()
        .map(|s| s.profile().expect("bank profile"))
        .collect();
    assert!(crest.windows(2).all(|pair| pair[0][1] == pair[1][0]));
    assert!(crest.iter().any(|pair| pair[0] != pair[1]));
}

#[test]
fn saturated_cells_tile_the_frame_including_the_partial_end() {
    let mut drift = SnowProfile::new(30);
    drift.set_edge(3..22, 25);
    for x in (3..22).cycle().take(190) {
        assert!(drift.deposit(crate::pixels::Pixels::px(x)));
    }
    let sprites = crate::SpriteBuffer::default();
    let sprites = drift.emit(sprites);
    let sprites = sprites.into_vec();
    let mut left = 3.0;
    for sprite in sprites {
        assert!(sprite.profile().is_some() && sprite.y + sprite.radii[1] == 25.0);
        assert_eq!(sprite.x - sprite.radii[0], left);
        left = sprite.x + sprite.radii[0];
    }
    assert_eq!(left, 22.0);
}

#[test]
fn clipping_keeps_partial_cells_and_never_draws_under_the_cover() {
    let mut drift = SnowProfile::new(20);
    drift.set_edge(0..20, 10);
    for x in [0.0, 6.0, 12.0, 18.0] {
        assert!(drift.deposit(x));
    }

    let sprites = crate::SpriteBuffer::default();
    let sprites = drift.emit_segment(5..8, sprites);
    let sprites = sprites.into_vec();
    assert_eq!(sprites.len(), 2);
    for sprite in sprites {
        assert!(sprite.radii[0] > 0.0);
        assert!(sprite.x - sprite.radii[0] >= 5.0);
        assert!(sprite.x + sprite.radii[0] <= 8.0);
    }
}

#[test]
fn deposits_only_on_the_half_open_edge_and_caps_height() {
    let mut drift = SnowProfile::new(20);
    drift.set_edge(0..20, 10);
    for outside in [-0.1, 20.0, f32::NAN] {
        assert!(!drift.deposit(outside));
    }
    assert!(drift.deposit(0.0));
    assert!((0.0..14.0).contains(&drift.heights()[0]) && drift.heights()[0] > 0.0);
    for _ in 0..100 {
        assert!(drift.deposit(0.0));
    }
    assert_eq!(drift.heights(), &[14.0, 0.0, 0.0, 0.0]);
}

#[test]
fn smoothing_spreads_snow_to_neighbours_without_losing_height() {
    for x in [0.0, 6.0] {
        let mut drift = SnowProfile::new(18);
        drift.set_edge(0..18, 10);
        assert!(drift.deposit(x));
        let before: f32 = drift.heights().iter().sum();
        drift.smooth(0.05);
        let after = drift.heights();
        assert!(after[1] > 0.0 && after[1] < before);
        assert!((after.iter().sum::<f32>() - before).abs() < 0.0001);
        if x == 6.0 {
            assert_eq!(after[0], after[2]);
            assert!(after[0] > 0.0);
        }
    }
}

#[test]
fn profile_follows_the_edge_and_stays_inside_both_ends() {
    let mut drift = SnowProfile::new(40);
    drift.set_edge(2..15, 20);
    for x in [2.0, 8.0, 14.0] {
        assert!(drift.deposit(x));
    }
    let before = crate::SpriteBuffer::with_capacity(drift.max_sprites());
    let before = drift.emit(before);
    let before = before.into_vec();
    assert_eq!(before.len(), 3);
    for sprite in &before {
        assert!(sprite.x - sprite.radii[0] >= 2.0 && sprite.x + sprite.radii[0] <= 15.0);
        assert!(sprite.y - sprite.radii[1] < 20.0);
        assert!((0.0..1.0).contains(&sprite.opacity));
    }
    drift.set_edge(12..25, 30);
    let after = crate::SpriteBuffer::default();
    let after = drift.emit(after);
    let after = after.into_vec();
    assert_eq!(after.len(), before.len());
    for (before, after) in before.iter().zip(&after) {
        assert_eq!(after.x - before.x, 10.0);
        assert_eq!(after.y - before.y, 10.0);
        assert_eq!(after.radii, before.radii);
    }
}

#[test]
fn clearing_or_resizing_discards_the_profile() {
    let mut drift = SnowProfile::new(20);
    drift.set_edge(2..18, 10);
    assert!(drift.deposit(3.0));
    drift.clear();
    assert!(drift.heights().iter().all(|&height| height == 0.0));
    assert!(drift.deposit(3.0));
    drift.set_edge(2..19, 10);
    assert!(drift.heights().iter().all(|&height| height == 0.0));
    drift.set_edge(0..0, 0);
    assert!(!drift.deposit(0.0));
    assert_eq!(drift.heights(), []);
}

#[test]
fn hit_test_matches_the_crest_and_inverted_ceiling() {
    let mut drift = SnowProfile::new(40);
    for top in [0, 40] {
        drift.set_edge(10..24, top);
        drift.clear();
        assert!(!drift.contains_snow([23.0, crate::pixels::Pixels::px(top)]));
        for _ in 0..10 {
            assert!(drift.deposit(23.0));
        }
        let sprites = crate::SpriteBuffer::default();
        let sprites = drift.emit(sprites);
        let sprites = sprites.into_vec();
        let [lo, hi] = sprites[0].profile().expect("strip");
        let depth = lo.midpoint(hi);
        let y = |d: f32| if top == 0 { d } else { 40.0 - d };
        assert!(drift.contains_snow([23.0, y(depth - 0.1)]));
        assert!(!drift.contains_snow([23.0, y(depth + 0.1)]));
        assert!(!drift.contains_snow([24.0, y(1.0)]));
        assert!(!drift.contains_snow([23.0, y(-1.0)]));
    }
}

#[test]
fn track_only_collects_new_snow_from_fully_visible_cells_with_room() {
    let mut drift = SnowProfile::new(40);
    drift.set_edge(10..30, 40);
    for x in [11., 18., 23., 29.] {
        assert!(drift.deposit(x));
    }
    let mass = drift.collect(11..30, [29., 11.], 500.);
    assert!((mass - 14.0 * 1.6).abs() < 0.001);
    assert_eq!(drift.heights(), &[1.6, 0., 0., 0.]);
    assert_eq!(drift.collect(11..30, [11., 29.], 500.), 0.);
    assert_eq!(drift.collect(10..30, [11., 11.], 3.), 3.);
    assert!((drift.heights()[0] - 1.1).abs() < 0.001);
}

#[test]
fn a_full_ball_leaves_the_far_end_of_a_fast_reverse_pass_untouched() {
    let mut drift = SnowProfile::new(40);
    drift.set_edge(10..30, 40);
    for x in [11., 18., 23., 29.] {
        assert!(drift.deposit(x));
    }
    assert_eq!(drift.collect(10..30, [29., 11.], 3.2), 3.2);
    assert_eq!(drift.heights(), &[1.6, 1.6, 1.6, 0.]);
}
