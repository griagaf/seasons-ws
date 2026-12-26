use std::time::Duration;

use seasons_core::{Effect, Effects, Motion, Rect, Sprite, Window, World};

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
    effects.frame(0.01, &mut Vec::new());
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
