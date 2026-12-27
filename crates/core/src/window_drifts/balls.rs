use std::f32::consts::PI;

use super::Profiles;
use crate::{Edge, Region, Sprite, Window, World};

pub(super) const LIMIT: usize = 16;
const MAX_AREA: f32 = PI * 24.0 * 24.0;

pub(super) struct Ball {
    support: Window,
    sprite: Sprite,
    area: f32,
}

impl Ball {
    fn edge<'a>(&self, world: &'a World) -> Option<&'a Edge> {
        world
            .edges()
            .iter()
            .find(|e| e.window.id == self.support.id)
    }
}

impl Ball {
    fn visible(&self, world: &World) -> bool {
        self.edge(world)
            .is_some_and(|e| e.segment_at(self.sprite.x).is_some())
    }

    fn emit(&self, out: &mut Vec<Sprite>) {
        let sprite = self.sprite;
        let radius = sprite.radii[0];
        let (sin, cos) = sprite.rotation.sin_cos();
        out.push(sprite);
        out.push(Sprite {
            x: sprite.x + radius * 0.47 * cos,
            y: sprite.y + radius * 0.47 * sin,
            radii: [radius * 0.26; 2],
            tint: [255; 3],
            ..sprite
        });
    }
}

impl Profiles {
    pub(crate) fn mold(&mut self, world: &World, point: Option<[f32; 2]>) -> bool {
        let active = self.active.take();
        let Some([x, y]) = point.filter(|p| p.iter().all(|v| v.is_finite())) else {
            return false;
        };
        let Some(index) = active.or_else(|| self.start(world, [x, y])) else {
            return false;
        };
        let ball = &mut self.balls[index];
        let Some(edge) = ball.edge(world) else {
            return false;
        };
        let Some(span) = edge.segment_at(ball.sprite.x) else {
            return false;
        };
        let Some(profile) = self.profiles.iter_mut().find(|p| p.id == ball.support.id) else {
            return false;
        };
        let next = x.max(span.start as f32).min(span.end as f32 - 0.5);
        let path = [ball.sprite.x, next];
        ball.area += profile.drift.collect(span, path, MAX_AREA - ball.area);
        if ball.area == 0.0 {
            self.balls.pop();
            return false;
        }
        let radius = (ball.area / PI).sqrt().max(3.0);
        ball.sprite.rotation += (next - ball.sprite.x) / radius;
        ball.sprite.x = next;
        ball.sprite.radii = [radius; 2];
        ball.sprite.y = (edge.window.bounds.top as f32 - radius).max(radius);
        self.active = Some(index);
        true
    }

    fn start(&mut self, world: &World, point: [f32; 2]) -> Option<usize> {
        let [x, y] = point;
        if let Some(index) = self.balls.iter().rposition(|b| {
            let sprite = b.sprite;
            (sprite.x - x).hypot(sprite.y - y) <= sprite.radii[0] && b.visible(world)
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
            region: Region::Light,
            tint: [204, 225, 247],
            ..Sprite::default()
        };
        self.balls.push(Ball {
            support: edge.window,
            sprite,
            area: 0.0,
        });
        Some(index)
    }

    pub(super) fn emit_balls(&self, world: &World, out: &mut Vec<Sprite>) {
        for ball in self.balls.iter().filter(|b| b.visible(world)) {
            ball.emit(out);
        }
    }
}

#[cfg(test)]
mod tests;
