use crate::{CursorPath, Sprite};

const MIN_PATH_PX: f32 = 1.0;
const SWEEP_TRANSFER: f32 = 0.1;
const MAX_IMPULSE_PX_PER_SEC: f32 = 240.0;
const TANGENCY_EPSILON_PX_SQUARED: f32 = 0.001;
const PUSH_PER_RADIUS_PX: f32 = 0.12;
const RESIDUAL_PX: f32 = 0.2;
const REACH: f32 = 120.0;
const SWEEP_SPEED: f32 = 900.0;
const BRUSH_RADIUS: f32 = 5.0;

#[cfg(test)]
mod tests;

pub(super) struct Gust {
    start: [f32; 2],
    direction: [f32; 2],
    length: f32,
}

impl Gust {
    pub fn new(path: CursorPath) -> Option<Self> {
        let dx = path.to[0] - path.from[0];
        let dy = path.to[1] - path.from[1];
        let length = dx.hypot(dy);
        if length < MIN_PATH_PX || !length.is_finite() {
            return None;
        }
        Some(Self {
            start: path.from,
            direction: [dx / length, dy / length],
            length,
        })
    }

    pub fn sweep_velocity(&self, dt: f32) -> Option<[f32; 2]> {
        let speed = self.length / dt;
        if speed < SWEEP_SPEED {
            return None;
        }
        let impulse = (speed * SWEEP_TRANSFER).min(MAX_IMPULSE_PX_PER_SEC);
        Some(self.direction.map(|v| v * impulse))
    }

    pub fn touches(&self, [x, y]: [f32; 2]) -> bool {
        let [dx, dy] = self.direction;
        let x = x - self.start[0];
        let y = y - self.start[1];
        let along = (x * dx + y * dy).clamp(0.0, self.length);
        let side_x = x - along * dx;
        let side_y = y - along * dy;
        // Include tangencies after rounding the unit direction.
        side_x * side_x + side_y * side_y
            <= BRUSH_RADIUS * BRUSH_RADIUS + TANGENCY_EPSILON_PX_SQUARED
    }

    pub fn pushed(&self, flake: &Sprite, pending: [f32; 2]) -> [f32; 2] {
        let [dx, dy] = self.direction;
        let x = flake.x - self.start[0];
        let y = flake.y - self.start[1];
        let side = x * dy - y * dx;
        let square = REACH * REACH - side * side;
        if square <= 0.0 {
            return pending;
        }
        let along = x * dx + y * dy;
        let half = square.sqrt();
        let low = (-along).max(-half);
        let high = (self.length - along).min(half);
        if high <= low {
            return pending;
        }
        // Integrate 1 - distance² / reach² over the part inside the circle.
        let mean = square - (low * low + low * high + high * high) / 3.0;
        let push = (high - low) * mean / (REACH * REACH) * flake.radii[0] * PUSH_PER_RADIUS_PX;
        [pending[0] + dx * push, pending[1] + dy * push]
    }
}

// This sentinel is written explicitly when the remaining motion is consumed.
#[allow(clippy::float_cmp)]
pub(super) fn drift(pending: [f32; 2], release: f32) -> ([f32; 2], [f32; 2]) {
    if pending == [0.0; 2] {
        return (pending, pending);
    }
    let remaining = pending.map(|v| v * (1.0 - release));
    if remaining[0].abs().max(remaining[1].abs()) < RESIDUAL_PX {
        return (pending, [0.0; 2]);
    }
    let step = pending.map(|v| v * release);
    (step, remaining)
}
