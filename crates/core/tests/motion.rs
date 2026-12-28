use std::time::Duration;

use seasons_core::{Effect, Effects, Motion, Rect, Snow, Sprite, Window, World};

#[test]
fn uniform_translation_carries_the_drift_without_releasing_particles() {
    let mut world = World::new(200, 200);
    let mut snow = Snow::new(200, 200);
    world.sync_at([window(1, 50, 80)], Duration::ZERO);
    snow.on_windows(&world);
    for _ in 0..15 {
        Effect::update(&mut snow, 0.05, &world);
    }
    let mut expected = Vec::new();
    Effect::emit(&snow, &world, &mut expected);
    assert!(expected.iter().any(|s| s.profile.is_some()));

    for step in 1..=8 {
        let time = Duration::from_millis(step * 20);
        world.sync_at([window(1, 50 + step as i32 * 4, 80)], time);
        snow.on_windows(&world);
        for sprite in &mut expected {
            if sprite.profile.is_some() {
                sprite.x += 4.0;
            }
        }
        let mut actual = Vec::new();
        Effect::emit(&snow, &world, &mut actual);
        assert_eq!(actual.len(), expected.len());
        assert!(actual == expected);
    }
}

#[test]
fn interval_velocities_are_compared_at_their_midpoints() {
    let mut world = World::new(200, 200);
    world.sync_at([window(1, 0, 0)], Duration::ZERO);
    world.sync_at([window(1, 5, 0)], Duration::from_millis(25));
    world.sync_at([window(1, 0, 5)], Duration::from_millis(75));
    assert_eq!(
        world.motion(1),
        Some(Motion {
            velocity: [-100.0, 100.0],
            acceleration: [-8000.0, (100.0_f64 / 0.0375) as f32],
        })
    );
}

#[test]
fn short_intervals_preserve_constant_velocity() {
    let mut world = World::new(200, 200);
    for ms in [0, 7, 20, 37, 46, 62] {
        world.sync_at([window(1, ms, 0)], Duration::from_millis(ms as u64));
        assert_eq!(world.motion(1).map(|m| m.acceleration), Some([0.0; 2]));
    }
}

#[test]
fn gaps_clock_resets_and_disappearance_discard_old_velocity() {
    let mut world = World::new(200, 200);
    for (ms, x) in [(0, 0), (10, 5), (200, 80), (200, 81), (100, 82)] {
        world.sync_at([window(1, x, 0)], Duration::from_millis(ms));
        if ms != 10 {
            assert_eq!(world.motion(1), Some(Motion::default()));
        }
    }
    world.sync_at([window(1, 85, 0)], Duration::from_millis(120));
    world.sync_at([], Duration::from_millis(130));
    assert_eq!(world.motion(1), None);
    world.sync_at([window(1, 0, 0)], Duration::from_millis(140));
    assert_eq!(world.motion(1), Some(Motion::default()));
}

fn window(id: usize, left: i32, top: i32) -> Window {
    Window {
        id,
        corner: 0,
        bounds: Rect {
            left,
            top,
            right: left + 50,
            bottom: top + 50,
        },
    }
}

#[test]
fn shake_requires_more_than_twenty_thousand_pixels_per_second_squared() {
    for (distance, shakes) in [(7, false), (8, false), (9, true)] {
        let mut effects = Effects::new(200, 200);
        effects.sync_at([window(1, 50, 80)], Duration::ZERO);
        let mut sprites = Vec::new();
        for _ in 0..15 {
            effects.frame(0.05, None, &mut sprites);
        }
        effects.sync_at([window(1, 54, 80)], Duration::from_millis(20));
        effects.frame(0.0, None, &mut sprites);
        let before = sprites.len();
        effects.sync_at([window(1, 58 - distance, 80)], Duration::from_millis(40));
        effects.frame(0.0, None, &mut sprites);
        assert_eq!(sprites.len() > before, shakes);
    }
}

#[test]
fn dragging_a_resize_handle_resets_translation_history() {
    let mut world = World::new(200, 200);
    world.sync_at([window(1, 0, 0)], Duration::ZERO);
    world.sync_at([window(1, 10, 0)], Duration::from_millis(20));
    let mut resized = window(1, 10, 0);
    resized.bounds.left = 0;
    world.sync_at([resized], Duration::from_millis(40));
    assert_eq!(world.motion(1), Some(Motion::default()));
    resized.bounds.left += 4;
    resized.bounds.right += 4;
    world.sync_at([resized], Duration::from_millis(60));
    assert_eq!(world.motion(1).map(|m| m.acceleration), Some([0.0; 2]));
}

struct Probe(std::vec::IntoIter<Motion>);

impl Effect for Probe {
    fn on_windows(&mut self, world: &World) {
        assert_eq!(world.motion(1), self.0.next());
    }

    fn update(&mut self, _: f32, _: &World) {}
    fn emit(&self, _: &World, _: &mut Vec<Sprite>) {}
}

#[test]
fn effects_receive_signed_motion_only_with_the_changed_snapshot() {
    let mut effects = Effects::new(200, 200);
    effects.sync_at([window(1, 0, 60)], Duration::ZERO);
    let moving = Motion {
        velocity: [100.0, -200.0],
        acceleration: [0.0; 2],
    };
    effects.add(Probe(vec![Motion::default(), moving].into_iter()));
    effects.sync_at([window(1, 5, 50)], Duration::from_millis(50));
    effects.frame(0.01, None, &mut Vec::new());
}

#[test]
fn constant_velocity_survives_reordering_and_irregular_intervals() {
    let mut world = World::new(200, 200);
    let other = window(2, 20, 20);
    world.sync_at([window(1, -10, 50), other], Duration::ZERO);
    assert_eq!(world.motion(1), Some(Motion::default()));
    world.sync_at([other, window(1, 0, 45)], Duration::from_millis(50));
    world.sync_at([window(1, 0, 45), other], Duration::from_millis(60));
    assert_eq!(world.motion(1), Some(Motion::default()));
    world.sync_at([other, window(1, 6, 42)], Duration::from_millis(80));
    assert_eq!(world.motion(2), Some(Motion::default()));
    assert_eq!(
        world.motion(1),
        Some(Motion {
            velocity: [200.0, -100.0],
            acceleration: [0.0; 2],
        })
    );
}
