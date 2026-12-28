//! Integrates unsupported snowballs and resolves the first surface hit in a step.

use super::{
    BOUNCE_PX_PER_SEC, BREAK_SPEED, Ball, GRAVITY_PX_PER_SEC2, RESTITUTION, SIDE_RETENTION,
};
use crate::pixels::Pixels;
use crate::{
    Window, World,
    window_drifts::{Landing, SnowSupport, first_contact},
};

impl Ball {
    pub(super) fn fly(&mut self, world: &World, profiles: &[SnowSupport], dt: f32) -> bool {
        let radius = self.sprite.radii[0];
        let from = [self.sprite.x, self.sprite.y + radius];
        self.sprite.y += (self.velocity[1] + (GRAVITY_PX_PER_SEC2 * 0.5) * dt) * dt;
        self.velocity[1] += GRAVITY_PX_PER_SEC2 * dt;
        self.sprite.x += self.velocity[0] * dt;
        self.sprite = self
            .sprite
            .rotated(self.sprite.rotation() + self.velocity[0] * dt / radius);
        let width = world.size()[0].px();
        if self.sprite.x + radius < 0.0 || self.sprite.x - radius >= width {
            return false;
        }
        let to = [self.sprite.x, self.sprite.y + radius];
        if let Some((x, _, _, edge)) =
            first_contact(profiles, world, [from, to], &Landing { ignore: None })
        {
            self.land(edge.window, x, from[1], dt);
        } else if self.sprite.y - radius >= world.size()[1].px() {
            return false;
        }

        true
    }

    fn land(&mut self, window: Window, x: f32, start_y: f32, dt: f32) {
        let radius = self.sprite.radii[0];
        let distance = window.bounds.top.px() - start_y;
        let initial = self.velocity[1] - GRAVITY_PX_PER_SEC2 * dt;
        let impact = (initial * initial + (2.0 * GRAVITY_PX_PER_SEC2) * distance)
            .max(0.0)
            .sqrt();
        self.sprite.x = x;
        self.sprite.y = (window.bounds.top.px() - radius).max(radius);
        if impact >= BREAK_SPEED {
            self.broken = true;
        } else if impact >= BOUNCE_PX_PER_SEC {
            self.velocity = [self.velocity[0] * SIDE_RETENTION, -RESTITUTION * impact];
        } else {
            self.support = Some(window);
            self.velocity = [0.0; 2];
        }
    }
}
