use std::f32::consts::PI;

use super::{GRAVITY_PX_PER_SEC2, MAX_SPILLS, Profiles, Spill};
use crate::{Edge, Region, Sprite, Window, World};

pub(super) const LIMIT: usize = 16;
mod contact;

const BOUNCE_PX_PER_SEC: f32 = 240.0;
const BREAK_SPEED: f32 = 360.0;
const SIDE_RETENTION: f32 = 0.55;
const RESTITUTION: f32 = 0.23;
const MAX_RADIUS_PX: f32 = 24.0;
const MAX_AREA: f32 = PI * MAX_RADIUS_PX * MAX_RADIUS_PX;
const MIN_RADIUS_PX: f32 = 3.0;
const BALL_TINT: [u8; 3] = [242, 249, 255];
const LIFT_PX: f32 = 8.0;
const EDGE_PX_PER_SEC: f32 = 42.0;
const MIN_TOSS_PX_PER_SEC: f32 = 60.0;
const MAX_TOSS_PX_PER_SEC: f32 = 840.0;
const TOSS_TRANSFER: f32 = 0.55;
const CHIP_SPREAD_PX_PER_SEC: f32 = 150.0;
const CHIP_LIFT_PX_PER_SEC: f32 = 20.0;
const CHIP_RANGE_PX_PER_SEC: f32 = 40.0;
const CHIP_PHASE: f32 = 3.7;
const CHIP_OPACITY: f32 = 0.96;
const CHIP_RATIO: f32 = 0.16;
const MIN_CHIP_PX: f32 = 1.6;
const MAX_CHIP_PX: f32 = 3.8;

pub(super) struct Ball {
    previous: [f32; 2],
    broken: bool,
    support: Option<Window>,
    sprite: Sprite,
    area: f32,
    velocity: [f32; 2],
}

impl Ball {
    fn edge<'a>(&self, world: &'a World) -> Option<&'a Edge> {
        let id = self.support?.id;
        world.edges().iter().find(|e| e.window.id == id)
    }

    fn visible(&self, world: &World) -> bool {
        self.edge(world)
            .is_some_and(|e| e.segment_at(self.sprite.x).is_some())
    }

    fn break_apart(&self, spills: &mut Vec<Spill>) {
        let count = (self.sprite.radii[0] as usize).min(MAX_SPILLS - spills.len());
        for index in 0..count {
            let variation = (index as f32 + 0.5) / count as f32;
            let position = [self.sprite.x, self.sprite.y];
            let velocity = [
                CHIP_SPREAD_PX_PER_SEC * (variation - 0.5),
                -CHIP_LIFT_PX_PER_SEC - CHIP_RANGE_PX_PER_SEC * (variation * CHIP_PHASE).fract(),
            ];
            let mut chip = Spill::new(position, velocity, variation);
            chip.sprite.opacity = CHIP_OPACITY;
            chip.sprite.radii = [(self.sprite.radii[0] * CHIP_RATIO)
                .clamp(MIN_CHIP_PX, MAX_CHIP_PX)
                + variation; 2];
            spills.push(chip);
        }
    }
}

impl Profiles {
    pub(super) fn sync_balls(&mut self, world: &World) {
        for (index, ball) in self.balls.iter_mut().enumerate() {
            let Some(previous) = ball.support else {
                continue;
            };
            let edge = ball.edge(world);
            ball.support = edge.map(|edge| edge.window);
            if let Some(window) = ball.support {
                let left = |w: Window| w.bounds.left as f32;
                ball.sprite.x += left(window) - left(previous);
                ball.previous[0] = ball.sprite.x;
                let radius = ball.sprite.radii[0];
                ball.sprite.y = (window.bounds.top as f32 - radius).max(radius);
                ball.previous[1] = ball.sprite.y;
                let support = window.support();
                if !(support.start as f32..support.end as f32).contains(&ball.sprite.x) {
                    ball.support = None;
                }
            }
            if self.active == Some(index) && !ball.visible(world) {
                self.active = None;
                self.cancelled = true;
            }
        }
    }

    pub(crate) fn mold(&mut self, world: &World, point: Option<[f32; 2]>) -> bool {
        let active = self.active.take();
        if std::mem::take(&mut self.cancelled) {
            return false;
        }
        let Some([x, y]) = point.filter(|p| p.iter().all(|v| v.is_finite())) else {
            return false;
        };
        let [width, height] = world.size();
        if !(0.0..width as f32).contains(&x) || !(0.0..height as f32).contains(&y) {
            return false;
        }
        let Some(index) = active.or_else(|| self.start(world, [x, y])) else {
            return false;
        };
        if active.is_none() {
            self.grip_y = y;
        }
        if self.balls[index].support.is_none() || y <= self.grip_y - LIFT_PX {
            self.carry(world, index, [x, y]);
            self.active = Some(index);
            return true;
        }
        let ball = &mut self.balls[index];
        let Some(edge) = ball.edge(world) else {
            return false;
        };
        let Some(span) = edge.segment_at(ball.sprite.x) else {
            return false;
        };
        let Some(profile) = self.profiles.iter_mut().find(|p| p.id == edge.window.id) else {
            return false;
        };
        let next = x.max(span.start as f32).min(span.end as f32 - 0.5);
        let path = [ball.sprite.x, next];
        let support = edge.window.support();
        let left = x < span.start as f32 && span.start == support.start && edge.free[0];
        let right = x >= span.end as f32 && span.end == support.end && edge.free[1];
        ball.area += profile.drift.collect(span, path, MAX_AREA - ball.area);
        if ball.area == 0.0 {
            self.balls.pop();
            return false;
        }
        let radius = (ball.area / PI).sqrt().max(MIN_RADIUS_PX);
        ball.sprite.rotation += (next - ball.sprite.x) / radius;
        ball.sprite.x = next;
        ball.sprite.radii = [radius; 2];
        ball.sprite.y = (edge.window.bounds.top as f32 - radius).max(radius);
        if left || right {
            ball.support = None;
            ball.velocity = [
                if left {
                    -EDGE_PX_PER_SEC
                } else {
                    EDGE_PX_PER_SEC
                },
                0.0,
            ];
            return false;
        }
        self.active = Some(index);
        true
    }

    pub(crate) fn toss(&mut self, [vx, vy]: [f32; 2]) {
        let Some(index) = self.active.take() else {
            return;
        };
        let ball = &mut self.balls[index];
        let speed = vx.hypot(vy);
        if ball.support.is_some() || !speed.is_finite() || speed < MIN_TOSS_PX_PER_SEC {
            return;
        }
        let transfer = TOSS_TRANSFER.min(MAX_TOSS_PX_PER_SEC / speed);
        ball.velocity = [vx * transfer, vy * transfer];
    }

    fn carry(&mut self, world: &World, index: usize, [x, y]: [f32; 2]) {
        let ball = &mut self.balls[index];
        let radius = ball.sprite.radii[0];
        let dx = x - ball.sprite.x;
        let feet = ball.sprite.y + radius;
        let target = world.edges().iter().find(|edge| {
            let top = edge.window.bounds.top as f32;
            feet <= top + 0.01 && y + radius >= top && y <= top && edge.segment_at(x).is_some()
        });
        if let Some(edge) = target {
            ball.support = Some(edge.window);
            ball.sprite.x = x;
            ball.sprite.y = (edge.window.bounds.top as f32 - radius).max(radius);
            ball.velocity = [0.; 2];
            self.grip_y = y;
            return;
        }
        ball.sprite.rotation += dx / radius;
        ball.sprite.x = x;
        ball.sprite.y = y;
        ball.support = None;
        ball.velocity = [0.0; 2];
    }

    fn start(&mut self, world: &World, point: [f32; 2]) -> Option<usize> {
        let [x, y] = point;
        if let Some(index) = self.balls.iter().rposition(|b| {
            let sprite = b.sprite;
            (sprite.x - x).hypot(sprite.y - y) <= sprite.radii[0]
                && (b.support.is_none() || b.visible(world))
        }) {
            return Some(index);
        }
        if self.balls.len() >= LIMIT {
            return None;
        }
        let (_, edge) = self.profiles.iter().zip(world.edges()).find(|(p, edge)| {
            edge.segment_at(point[0]).is_some() && p.drift.contains_snow(point)
        })?;
        let index = self.balls.len();
        let sprite = Sprite {
            x: point[0],
            region: Region::Snowball,
            tint: BALL_TINT,
            ..Sprite::default()
        };
        self.balls.push(Ball {
            previous: point,
            broken: false,
            support: Some(edge.window),
            sprite,
            area: 0.0,
            velocity: [0.0; 2],
        });
        Some(index)
    }

    pub(super) fn fall(&mut self, world: &World, dt: f32) {
        let bottom = world.size()[1] as f32;
        let mut kept = 0;
        let mut active = None;
        for index in 0..self.balls.len() {
            let ball = &mut self.balls[index];
            if ball.support.is_none() && self.active != Some(index) {
                let radius = ball.sprite.radii[0];
                let from = [ball.sprite.x, ball.sprite.y + radius];
                ball.sprite.y += (ball.velocity[1] + (GRAVITY_PX_PER_SEC2 * 0.5) * dt) * dt;
                ball.velocity[1] += GRAVITY_PX_PER_SEC2 * dt;
                ball.sprite.x += ball.velocity[0] * dt;
                ball.sprite.rotation += ball.velocity[0] * dt / radius;
                let width = world.size()[0] as f32;
                if ball.sprite.x + radius < 0.0 || ball.sprite.x - radius >= width {
                    continue;
                }
                let to = [ball.sprite.x, ball.sprite.y + radius];
                if let Some((x, _, _, edge)) = super::first_contact(
                    &mut self.profiles,
                    world,
                    [from, to],
                    &super::Landing { ignore: None },
                ) {
                    let distance = edge.window.bounds.top as f32 - from[1];
                    let initial = ball.velocity[1] - GRAVITY_PX_PER_SEC2 * dt;
                    let impact = (initial * initial + (2.0 * GRAVITY_PX_PER_SEC2) * distance)
                        .max(0.0)
                        .sqrt();
                    ball.sprite.x = x;
                    ball.sprite.y = (edge.window.bounds.top as f32 - radius).max(radius);
                    if impact >= BREAK_SPEED {
                        ball.broken = true;
                    } else if impact >= BOUNCE_PX_PER_SEC {
                        ball.velocity = [ball.velocity[0] * SIDE_RETENTION, -RESTITUTION * impact];
                    } else {
                        ball.support = Some(edge.window);
                        ball.velocity = [0.0; 2];
                    }
                } else if ball.sprite.y - radius >= bottom {
                    continue;
                }
            }
            if self.active == Some(index) {
                active = Some(kept);
            }
            self.balls.swap(index, kept);
            kept += 1;
        }
        self.active = active;
        self.balls.truncate(kept);
        if !self.balls.is_empty() {
            self.collide(world);
        }
        self.resolve_impacts(world);
    }

    pub(super) fn emit_balls(&self, world: &World, out: &mut Vec<Sprite>) {
        for ball in self
            .balls
            .iter()
            .filter(|b| b.support.is_none() || b.visible(world))
        {
            out.push(ball.sprite);
        }
    }
}

#[cfg(test)]
mod tests;
