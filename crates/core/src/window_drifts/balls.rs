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
        let visible = self.balls.iter().filter(|b| {
            b.edge(world)
                .is_some_and(|e| e.segment_at(b.sprite.x).is_some())
        });
        out.extend(visible.map(|b| b.sprite));
    }
}
