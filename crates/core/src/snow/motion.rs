//! Integrate airborne motion using the configured breeze and cursor impulses.

use super::{
    Sprite,
    gust::{self, Gust},
};

const WIND_RESPONSE_PER_PX: f32 = 0.58;
const FALL_PX_PER_SEC: f32 = 13.0;
const FALL_PER_RADIUS_PER_SEC: f32 = 15.0;

pub(super) fn wrapped(position: f32, extent: f32, radius: f32) -> f32 {
    let edge = extent + radius;
    if position > edge || position < -radius {
        (position + radius).rem_euclid(edge + radius) - radius
    } else {
        position
    }
}

pub(super) struct FlakeMotion {
    pub(super) gust: Option<Gust>,
    pub(super) release: Option<f32>,
    pub(super) dt: f32,
    pub(super) wind: f32,
}

impl FlakeMotion {
    pub(super) fn step(&self, sprite: Sprite, mut pending: [f32; 2]) -> ([f32; 2], [f32; 2]) {
        let [radius_x, radius_y] = sprite.radii;
        let dx = self.wind * radius_x * WIND_RESPONSE_PER_PX * self.dt;
        let dy = (FALL_PX_PER_SEC + FALL_PER_RADIUS_PER_SEC * radius_y) * self.dt;

        if let Some(gust) = &self.gust {
            pending = gust.pushed(&sprite, pending);
        }
        let ([gx, gy], pending) = self
            .release
            .map_or(([0.0; 2], pending), |r| gust::drift(pending, r));
        let x = sprite.x + dx + gx;
        let y = sprite.y + dy + gy;
        ([x, y], pending)
    }
}
