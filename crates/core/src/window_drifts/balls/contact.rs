use super::{Ball, WindowSnow};
use crate::World;
use crate::pixels::Pixels;

impl Ball {
    fn center(&self) -> [f32; 2] {
        [self.sprite.x, self.sprite.y]
    }

    fn contact(&self, other: &Self) -> Option<(f32, [f32; 2])> {
        let [left_x, left_y] = self.previous;
        let [right_x, right_y] = other.previous;
        let (dx, dy) = (left_x - right_x, left_y - right_y);
        let (vx, vy) = (
            self.sprite.x - other.sprite.x - dx,
            self.sprite.y - other.sprite.y - dy,
        );
        let speed2 = vx * vx + vy * vy;
        let radius = self.sprite.radii[0] + other.sprite.radii[0];
        let gap = dx * dx + dy * dy - radius * radius;
        let approach = -(dx * vx + dy * vy);
        let time = contact_fraction(gap, approach, speed2)?;
        Some((
            time,
            [
                (left_x + right_x + (self.sprite.x + other.sprite.x - left_x - right_x) * time)
                    * 0.5,
                (left_y + right_y + (self.sprite.y + other.sprite.y - left_y - right_y) * time)
                    * 0.5,
            ],
        ))
    }
}

// The smaller root is the first contact. The rationalized form avoids cancellation.
fn contact_fraction(gap: f32, approach: f32, speed2: f32) -> Option<f32> {
    let t = if gap < 0.0 {
        0.0
    } else {
        if approach <= 0.0 {
            return None;
        }
        let discriminant = approach * approach - speed2 * gap;
        if discriminant < 0.0 {
            return None;
        }
        let fraction = gap / (approach + discriminant.sqrt());
        if fraction > 1.0 {
            return None;
        }
        fraction
    };
    Some(t)
}

impl WindowSnow {
    // A displacement of even one representable step can cross a contact boundary.
    #[allow(clippy::float_cmp)]
    pub(super) fn collide(&mut self, world: &World) {
        let mut visible = [false; super::LIMIT];
        let mut moved = [false; super::LIMIT];
        for (i, b) in self.balls.iter().enumerate() {
            visible[i] = b.support.is_none() || b.visible(world);
            moved[i] = b.center() != b.previous || self.active == Some(i);
        }
        if !moved.contains(&true) {
            return;
        }
        let mut i = 0;
        while i < self.balls.len() {
            let a = &self.balls[i];
            let hit = (i + 1..self.balls.len())
                .filter_map(|j| {
                    let b = &self.balls[j];
                    if !visible[i] || !visible[j] || !(moved[i] || moved[j]) {
                        return None;
                    }
                    let (time, point) = a.contact(b)?;
                    Some((time, j, point))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, j, point)) = hit {
                let area = self.balls[i].area + self.balls[j].area;
                let radius = self.balls[i].sprite.radii[0].max(self.balls[j].sprite.radii[0]);
                let first = self.spills.len();
                for index in [j, i] {
                    self.shatter(index, point);
                    visible[index] = visible[self.balls.len()];
                    moved[index] = moved[self.balls.len()];
                }
                self.drop_pile(world, point, area, radius, first);
            } else {
                i += 1;
            }
        }
        for ball in &mut self.balls {
            ball.previous = ball.center();
        }
    }

    fn drop_pile(&mut self, world: &World, [x, y]: [f32; 2], area: f32, radius: f32, first: usize) {
        let bottom = world.size()[1].px();
        if let Some((_, span, index, edge)) = super::super::first_contact(
            &self.profiles,
            world,
            [[x, y - 0.5], [x, bottom]],
            &super::super::Landing { ignore: None },
        ) {
            if edge.window.bounds.top.px() - y > radius + 1.0
                && let Some(chunk) = self.spills.get_mut(first)
            {
                chunk.landing = Some(super::super::Landing { ignore: None });
                chunk.velocity = [0., 15.];
                chunk.pile_area = area;
                chunk.sprite.radii = [radius.clamp(2., 6.); 2];
            } else {
                self.profiles[index].drift.pile(span, x, area);
            }
        }
    }

    // A ball may hit another one before reaching the frame in the same step.
    pub(super) fn resolve_impacts(&mut self, world: &World) {
        for index in (0..self.balls.len()).rev() {
            let b = &self.balls[index];
            if !b.broken {
                continue;
            }
            let [x, y] = b.center();
            let top = y + b.sprite.radii[0];
            if let Some((_, span, support_index, _)) = super::super::first_contact(
                &self.profiles,
                world,
                [[x, top - 0.5], [x, top + 0.5]],
                &super::super::Landing { ignore: None },
            ) {
                self.profiles[support_index].drift.pile(span, x, b.area);
            }
            self.shatter(index, [x, y]);
        }
    }

    fn shatter(&mut self, index: usize, [x, y]: [f32; 2]) {
        let mut ball = self.balls.swap_remove(index);
        ball.sprite.x = x;
        ball.sprite.y = y;
        let room = super::MAX_SPILLS - self.spills.len();
        self.spills.extend(ball.fragments(room));
        if self.active == Some(index) {
            self.active = None;
            self.cancelled = true;
        } else if self.active == Some(self.balls.len()) {
            self.active = Some(index);
        }
    }
}
