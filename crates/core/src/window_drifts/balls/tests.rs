// Carried coordinates, retained areas and velocities are copied without interpolation.
#![allow(clippy::float_cmp)]

use super::*;
use crate::Rect;
use std::time::Duration;

fn window(id: usize, top: i32) -> Window {
    Window {
        id,
        corner: 0,
        bounds: Rect {
            left: 10,
            top,
            right: 130,
            bottom: top + 50,
        },
    }
}

fn loaded() -> (World, WindowSnow) {
    let mut world = World::new(200, 400);
    world.sync_at([window(1, 50)], Duration::ZERO);
    let mut scene = WindowSnow::new();
    scene.sync(&world);
    for x in (10..130).step_by(6) {
        for _ in 0..8 {
            assert!(
                scene.profiles[0]
                    .drift
                    .deposit(crate::pixels::Pixels::px(x))
            );
        }
    }
    (world, scene)
}

#[test]
fn rolling_emits_one_dense_body_with_its_rotation() {
    let (world, mut scene) = loaded();
    assert!(scene.mold(&world, Some([25., 49.])));
    assert!(scene.mold(&world, Some([85., 49.])));
    let sprites = crate::SpriteBuffer::default();
    let sprites = scene.emit_balls(&world, sprites);
    let sprites = sprites.into_vec();
    assert_eq!(sprites.len(), 1);
    assert_eq!(sprites[0].region(), Region::Snowball);
    assert_eq!(sprites[0].opacity, 1.0);
    assert!(sprites[0].rotation() > 0.0);
}

#[test]
fn rolling_grows_rotates_and_can_resume_on_an_empty_track() {
    let (world, mut scene) = loaded();
    assert!(!scene.mold(&world, Some([13., 51.])));
    assert!(scene.mold(&world, Some([13., 49.])));
    let seed = scene.balls[0].sprite;
    assert!(scene.mold(&world, Some([73., 49.])));
    let grown = scene.balls[0].sprite;
    assert!(grown.radii[0] > seed.radii[0]);
    assert!(grown.rotation() > 0.);
    assert!(
        scene.profiles[0].drift.heights()[..11]
            .iter()
            .all(|&h| h == 0.)
    );
    assert!(!scene.mold(&world, None));
    assert!(scene.mold(&world, Some([73., grown.y])));
    assert!(scene.mold(&world, Some([13., 49.])));
    assert_eq!(scene.balls.len(), 1);
    assert_eq!(scene.balls[0].sprite.radii, grown.radii);
}

#[test]
fn moving_support_carries_the_ball_and_occlusion_releases_it() {
    let (mut world, mut scene) = loaded();
    assert!(scene.mold(&world, Some([25., 49.])));
    let mut support = window(1, 80);
    support.bounds.left += 20;
    support.bounds.right += 20;
    world.sync_at([support], Duration::ZERO);
    scene.sync(&world);
    let sprite = scene.balls[0].sprite;
    assert_eq!(sprite.x, 45.);
    assert_eq!(sprite.y + sprite.radii[0], 80.);
    let mut cover = window(2, 60);
    cover.bounds.right = 60;
    world.sync_at([cover, support], Duration::ZERO);
    scene.sync(&world);
    assert_eq!(scene.active, None);
    assert!(!scene.mold(&world, Some([45., 79.])));
    assert!(!scene.balls[0].visible(&world));
    world.sync_at([support], Duration::ZERO);
    scene.sync(&world);
    assert!(scene.balls[0].visible(&world));
    assert!(scene.mold(&world, Some([45., sprite.y])));
    assert!(!scene.mold(&world, Some([45., 400.])));
    assert_eq!(scene.active, None);
}

#[test]
fn rolling_off_a_free_end_lands_on_the_first_exposed_lower_edge() {
    let (mut world, mut scene) = loaded();
    let mut lower = window(2, 95);
    lower.bounds.right = 195;
    let mut far = window(3, 125);
    far.bounds.right = 195;
    world.sync_at([far, lower, window(1, 50)], Duration::ZERO);
    scene.sync(&world);
    assert!(scene.mold(&world, Some([25., 49.])));
    assert!(!scene.mold(&world, Some([135., 49.])));
    assert_eq!(scene.active, None);
    assert_eq!(scene.balls[0].support, None);
    let radius = scene.balls[0].sprite.radii;
    for _ in 0..10 {
        scene.smooth(&world, 0.05);
    }
    assert_eq!(scene.balls[0].support, Some(lower));
    assert_eq!(scene.balls[0].sprite.radii, radius);
    assert_eq!(scene.balls[0].sprite.y + radius[0], 95.);
}

#[test]
fn closing_the_support_cancels_the_roll_and_a_hard_impact_uses_remaining_slots() {
    let (mut world, mut scene) = loaded();
    assert!(scene.mold(&world, Some([25., 49.])));
    assert!(scene.mold(&world, Some([85., 49.])));
    world.sync_at([window(2, 200)], Duration::ZERO);
    scene.sync(&world);
    assert_eq!(scene.active, None);
    assert!(scene.balls[0].support.is_none());
    scene.spills.clear();
    for _ in 0..MAX_SPILLS - 2 {
        scene.spills.push(Spill::new([1., 1.], [0., 0.], 0.));
    }
    for _ in 0..16 {
        scene.fall(&world, 0.05);
    }
    assert!(scene.balls.is_empty());
    assert_eq!(scene.spills.len(), MAX_SPILLS);
    let pile = scene.profiles[0].drift.heights();
    assert!(pile.iter().any(|&h| h > 5.0));
    assert!(pile.iter().all(|&h| h <= 14.0));
    assert!(scene.spills[MAX_SPILLS - 1].velocity[0] > 0.);
    assert!(scene.spills[MAX_SPILLS - 2].velocity[0] < 0.);
}

#[test]
fn closing_the_support_does_not_transfer_an_active_gesture_to_new_snow() {
    let (mut world, mut scene) = loaded();
    assert!(scene.mold(&world, Some([25., 49.])));
    world.sync_at([window(2, 55)], Duration::ZERO);
    scene.sync(&world);
    for _ in 0..8 {
        scene.profiles[0].drift.deposit(25.);
    }
    assert!(!scene.mold(&world, Some([25., 54.])));
    assert_eq!(scene.balls.len(), 1);
    assert!(!scene.mold(&world, None));
    assert!(scene.mold(&world, Some([25., 54.])));
}

#[test]
fn reaching_the_limit_preserves_the_next_cell_and_a_lost_ball_frees_space() {
    let (world, mut scene) = loaded();
    // A single layer gives radius 3, so adjacent centers fit six pixels apart.
    scene.profiles[0].drift.clear();
    for x in (10..130).step_by(6) {
        scene.profiles[0]
            .drift
            .deposit(crate::pixels::Pixels::px(x));
    }
    let buffer = scene.balls.as_ptr();
    for index in 0..LIMIT {
        let x = 13. + 6. * f32::from(u16::try_from(index).expect("bounded ball slot"));
        assert!(scene.mold(&world, Some([x, 49.75])));
        assert!(!scene.mold(&world, None));
    }
    let before = scene.profiles[0].drift.heights()[LIMIT];
    assert!(!scene.mold(&world, Some([109., 49.75])));
    assert_eq!(scene.profiles[0].drift.heights()[LIMIT], before);
    assert!(scene.mold(&world, Some([13., 49.])));
    assert!(!scene.mold(&world, Some([3., 49.])));
    assert!(scene.mold(&world, Some([19., 49.])));
    for _ in 0..30 {
        scene.fall(&world, 0.05);
    }
    assert_eq!(scene.active, Some(0));
    assert_eq!(scene.balls.len(), LIMIT - 1);
    assert!(!scene.mold(&world, None));
    assert!(scene.mold(&world, Some([109., 49.75])));
    assert_eq!(scene.balls.len(), LIMIT);
    assert_eq!(scene.balls.as_ptr(), buffer);
}

#[test]
fn fast_tracks_stop_before_a_cover_and_resize_can_remove_support() {
    let (mut world, mut scene) = loaded();
    let mut cover = window(2, 45);
    cover.bounds.left = 47;
    cover.bounds.right = 62;
    world.sync_at([cover, window(1, 50)], Duration::ZERO);
    scene.sync(&world);
    let heights = scene.profiles[1].drift.heights().to_vec();
    assert!(scene.mold(&world, Some([25., 49.])));
    assert!(scene.mold(&world, Some([120., 49.])));
    assert_eq!(scene.balls[0].sprite.x, 46.5);
    assert_eq!(&scene.profiles[1].drift.heights()[6..], &heights[6..]);
    let mut smaller = window(1, 50);
    smaller.bounds.right = 30;
    world.sync_at([smaller], Duration::ZERO);
    scene.sync(&world);
    assert_eq!(scene.active, None);
    assert_eq!(scene.balls[0].support, None);
}

#[test]
fn lift_carries_the_ball_without_collecting_more_and_release_restores_gravity() {
    let (world, mut scene) = loaded();
    assert!(scene.mold(&world, Some([25., 49.])));
    assert!(scene.mold(&world, Some([55., 49.])));
    let area = scene.balls[0].area;
    assert!(scene.mold(&world, Some([55., 42.])));
    assert!(scene.balls[0].support.is_some());
    assert!(scene.mold(&world, Some([75., 23.])));
    scene.fall(&world, 0.05);
    assert_eq!(scene.balls[0].sprite.y, 23.);
    assert_eq!(scene.balls[0].area, area);
    assert!(scene.balls[0].support.is_none());
    assert!(!scene.mold(&world, None));
    scene.fall(&world, 0.05);
    assert!(scene.balls[0].sprite.y > 23.);
    assert!(scene.mold(&world, Some([75., 24.])));
}

#[test]
fn release_limits_impulse_and_rotates_during_a_throw() {
    let (world, mut scene) = loaded();
    scene.mold(&world, Some([25., 49.]));
    scene.mold(&world, Some([35., 30.]));
    scene.toss([3000., -4000.]);
    scene.fall(&world, 0.02);
    let b = &scene.balls[0];
    assert!(b.sprite.x > 35. && b.sprite.y < 30.);
    assert!(b.velocity[0].hypot(b.velocity[1]) <= 840.);
    assert!(b.sprite.rotation() > 0.);
    assert!(scene.active.is_none());
}

#[test]
fn fast_flight_breaks_both_balls_on_contact_and_builds_a_shared_mound() {
    let (world, mut scene) = loaded();
    for x in [25., 85.] {
        assert!(scene.mold(&world, Some([x, 49.])));
        scene.mold(&world, None);
    }
    scene.profiles[0].drift.clear();
    scene.fall(&world, 0.01);
    let b = &mut scene.balls[0];
    b.support = None;
    b.velocity = [1500., 0.];
    scene.fall(&world, 0.05);
    assert!(scene.balls.is_empty());
    assert!(!scene.spills.is_empty());
    let heights = scene.profiles[0].drift.heights();
    assert!(heights[11..14].iter().any(|&h| h > 3.0));
    assert_eq!(heights[0], 0.0);
}

#[test]
fn medium_impact_bounces_once_then_rests_on_the_support() {
    let (world, mut scene) = loaded();
    scene.mold(&world, Some([43., 49.]));
    scene.mold(&world, Some([43., 30.]));
    scene.toss([60., 500.]);
    for _ in 0..3 {
        scene.fall(&world, 0.02);
    }
    let ball = &scene.balls[0];
    assert!(ball.support.is_none());
    assert!(ball.velocity[1] < 0.);
    for _ in 0..20 {
        scene.fall(&world, 0.02);
    }
    assert_eq!(scene.balls[0].support, Some(window(1, 50)));
    assert_eq!(scene.balls[0].velocity, [0.; 2]);
}

#[test]
fn a_drop_from_rest_keeps_its_horizontal_position() {
    let (world, mut scene) = loaded();
    scene.mold(&world, Some([43., 49.]));
    scene.mold(&world, Some([60., 30.]));
    scene.toss([0., 0.]);
    for _ in 0..20 {
        scene.fall(&world, 0.02);
    }
    assert_eq!(scene.balls[0].sprite.x, 60.);
    assert_eq!(scene.balls[0].support, Some(window(1, 50)));
}

#[test]
fn carrying_back_to_an_open_edge_places_the_ball_and_restarts_the_roll() {
    let (world, mut scene) = loaded();
    scene.mold(&world, Some([25., 49.]));
    scene.mold(&world, Some([25., 20.]));
    assert!(scene.mold(&world, Some([85., 49.])));
    assert_eq!(scene.balls[0].support, Some(window(1, 50)));
    assert!(scene.mold(&world, Some([97., 49.])));
    assert_eq!(scene.balls[0].sprite.x, 97.);
    scene.toss([300., 0.]);
    assert_eq!(scene.balls[0].velocity, [0.; 2]);
}

#[test]
fn dragging_through_a_second_ball_consumes_the_capture_until_release() {
    let (world, mut scene) = loaded();
    scene.mold(&world, Some([91., 49.]));
    scene.mold(&world, None);
    scene.mold(&world, Some([25., 49.]));
    scene.fall(&world, 0.02);
    scene.mold(&world, Some([97., 49.]));
    scene.fall(&world, 0.02);
    assert!(scene.balls.is_empty());
    assert_eq!(scene.active, None);
    assert!(!scene.mold(&world, Some([115., 49.])));
}

#[test]
fn airborne_collision_sends_snow_down_to_the_frame_after_a_delay() {
    let (world, mut scene) = loaded();
    for x in [25., 85.] {
        scene.mold(&world, Some([x, 49.]));
        scene.mold(&world, None);
    }
    scene.profiles[0].drift.clear();
    for b in &mut scene.balls {
        b.support = None;
        b.previous = [55., 10.];
        b.sprite.x = 55.;
        b.sprite.y = 10.;
    }
    scene.smooth(&world, 0.02);
    assert!(scene.balls.is_empty());
    assert!(scene.profiles[0].drift.heights().iter().all(|&h| h == 0.));
    for _ in 0..10 {
        scene.smooth(&world, 0.05);
    }
    assert!(scene.profiles[0].drift.heights().iter().any(|&h| h > 1.0));
}

#[test]
fn a_fast_vertical_hit_reaches_the_other_ball_before_the_frame() {
    let (world, mut scene) = loaded();
    for x in [25., 85.] {
        scene.mold(&world, Some([x, 49.]));
        scene.mold(&world, None);
    }
    scene.fall(&world, 0.01);
    let b = &mut scene.balls[0];
    b.support = None;
    b.previous = [85., 20.];
    b.sprite.x = 85.;
    b.sprite.y = 20.;
    b.velocity = [0., 800.];
    scene.fall(&world, 0.05);
    assert!(scene.balls.is_empty());
    assert!(scene.spills.len() >= 8);
}
