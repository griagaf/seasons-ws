use super::{Ball, Profiles};
use crate::World;

impl Ball {
    fn center(&self) -> [f32; 2] {
        [self.sprite.x, self.sprite.y]
    }

    fn contact(&self, other: &Self) -> Option<[f32; 2]> {
        let [x, y] = self.previous;
        let [u, v] = other.previous;
        let (dx, dy) = (x - u, y - v);
        let (vx, vy) = (
            self.sprite.x - other.sprite.x - dx,
            self.sprite.y - other.sprite.y - dy,
        );
        let speed2 = vx * vx + vy * vy;
        let t = if speed2 > 0.0 {
            (-(dx * vx + dy * vy) / speed2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let radius = self.sprite.radii[0] + other.sprite.radii[0];
        if (dx + vx * t).hypot(dy + vy * t) >= radius {
            return None;
        }
        Some([
            (x + u + (self.sprite.x + other.sprite.x - x - u) * t) * 0.5,
            (y + v + (self.sprite.y + other.sprite.y - y - v) * t) * 0.5,
        ])
    }
}

impl Profiles {
    pub(super) fn collide(&mut self, world: &World) {
        let mut i = 0;
        while i < self.balls.len() {
            let a = &self.balls[i];
            let hit = (i + 1..self.balls.len()).find_map(|j| {
                let b = &self.balls[j];
                if (a.support.is_some() && !a.visible(world))
                    || (b.support.is_some() && !b.visible(world))
                {
                    return None;
                }
                Some((j, a.contact(b)?))
            });
            if let Some((j, point)) = hit {
                let area = self.balls[i].area + self.balls[j].area;
                self.shatter(j, point);
                self.shatter(i, point);
                let [x, y] = point;
                let bottom = world.size()[1] as f32;
                if let Some((_, span, drift, _)) = super::super::first_contact(
                    &mut self.profiles,
                    world,
                    [[x, y - 0.5], [x, bottom]],
                    &super::super::Landing { ignore: None },
                ) {
                    drift.pile(span, x, area);
                }
            } else {
                i += 1;
            }
        }
        for ball in &mut self.balls {
            ball.previous = ball.center();
        }
    }

    fn shatter(&mut self, index: usize, [x, y]: [f32; 2]) {
        let mut ball = self.balls.swap_remove(index);
        ball.sprite.x = x;
        ball.sprite.y = y;
        ball.break_apart(&mut self.spills);
        if self.active == Some(index) {
            self.active = None;
            self.cancelled = true;
        } else if self.active == Some(self.balls.len()) {
            self.active = Some(index);
        }
    }
}
