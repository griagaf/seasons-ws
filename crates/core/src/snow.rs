use crate::pixels::Pixels;
use crate::{Effect, FrameInput, Interactive, Sprite, World, window_drifts::WindowSnow};

mod gust;
mod parameters;
mod population;
#[cfg(test)]
mod sweep_tests;

use gust::Gust;

// Each depth layer couples base radius in pixels, opacity and sRGB tint.
const LAYERS: [(f32, f32, [u8; 3]); 3] = [
    (1.1, 0.32, [218, 233, 251]),
    (1.8, 0.48, [232, 244, 255]),
    (2.7, 0.68, [249, 252, 255]),
];
const RADIUS_MIN_RATIO: f32 = 0.8;
const RADIUS_VARIATION: f32 = 0.4;
const OPACITY_MIN_RATIO: f32 = 0.82;
const OPACITY_VARIATION: f32 = 0.18;
const MAX_STEP_SECONDS: f32 = 0.05;
const WIND_CYCLE_SECONDS: f32 = std::f32::consts::TAU * 8.0;
const BREEZE_PX_PER_SEC: f32 = 10.0;
const BREEZE_RAD_PER_SEC: f32 = 0.25;
const RIPPLE_PX_PER_SEC: f32 = 5.0;
const RIPPLE_RAD_PER_SEC: f32 = 0.875;
const WIND_RESPONSE_PER_PX: f32 = 0.58;
const FALL_PX_PER_SEC: f32 = 13.0;
const FALL_PER_RADIUS_PER_SEC: f32 = 15.0;
const GUST_SECONDS: f32 = 0.5;
const GUST_DECAY_PER_SEC: f32 = 12.0;

const PARTICLE_COUNT: usize = parameters::CONTROLS[0].initial().cast_unsigned() as usize;
const MAX_FLAKES: usize = parameters::CONTROLS[0].limits()[1].cast_unsigned() as usize;
const COLLISION_STRIDE: usize = 4;

/// A deterministic snowfall with height profiles and a bounded fragment pool.
pub struct Snow {
    sprites: Vec<Sprite>,
    share: population::Share,
    active: usize,
    pending: Vec<[f32; 2]>,
    speed: f32,
    scale: f32,
    opacity: f32,
    wind_strength: f32,
    gust_left: f32,
    width: f32,
    height: f32,
    wind_time: f32,
    seed: Samples,
    profiles: WindowSnow,
    output: crate::SpriteBuffer,
}

impl Snow {
    /// Stable control grids shared by the snow layer, preferences and panel.
    pub const PARAMS: &'static [crate::ParamSpec] = &parameters::CONTROLS;

    #[must_use]
    /// Seeds flakes across a physical display, clamping each zero extent to one pixel.
    pub fn new(width: u32, height: u32) -> Self {
        let width = width.max(1).px();
        let height = height.max(1).px();
        let mut seed = Samples(0x85e2_31d5);
        let mut respawn_seed = seed;
        let sprites = (0..MAX_FLAKES)
            .map(|index| {
                // Preserve the respawn sequence of the original default population.
                if index == PARTICLE_COUNT {
                    respawn_seed = seed;
                }
                let (radius, opacity, tint) = LAYERS[index % LAYERS.len()];
                Sprite {
                    x: seed.next() * width,
                    y: seed.next() * height,
                    radii: [radius * (RADIUS_MIN_RATIO + RADIUS_VARIATION * seed.next()); 2],
                    tint,
                    opacity: opacity * (OPACITY_MIN_RATIO + OPACITY_VARIATION * seed.next()),
                    ..Sprite::default()
                }
            })
            .collect();
        Self {
            sprites,
            share: population::Share::default(),
            active: PARTICLE_COUNT,
            pending: vec![[0.0; 2]; MAX_FLAKES],
            speed: 1.0,
            scale: 1.0,
            opacity: 1.0,
            wind_strength: 1.0,
            gust_left: 0.0,
            width,
            height,
            wind_time: 0.0,
            seed: respawn_seed,
            profiles: WindowSnow::new(),
            output: crate::SpriteBuffer::with_capacity(MAX_FLAKES),
        }
    }

    pub(crate) fn distributed(mut self, previous: u128, area: u128, total: u128) -> Self {
        self.share = population::Share::new(previous, area, total);
        self.active = self.share.count(PARTICLE_COUNT);
        self
    }

    fn advance(&mut self, input: FrameInput, world: &World) {
        let dt = input.seconds();
        if dt <= 0.0 || !dt.is_finite() {
            return;
        }

        let gust = self.apply_stroke(input, world);
        let release = self.gust_release(dt, gust.is_some());
        let dt = dt.min(MAX_STEP_SECONDS) * self.speed;
        let motion = FlakeMotion {
            gust,
            release,
            dt,
            wind: self.wind(dt) * self.wind_strength,
        };
        for (index, sprite) in self.sprites[..self.active].iter_mut().enumerate() {
            let ([x, y], remaining) = motion.step(*sprite, self.pending[index]);
            let [radius_x, radius_y] = sprite.radii;
            let from = [sprite.x, sprite.y + radius_y];
            let to = [x, y + radius_y];
            let respawn = index < self.active / COLLISION_STRIDE
                && (y > self.height + radius_y || self.profiles.settle(world, from, to));
            if respawn {
                self.pending[index] = [0.0; 2];
                sprite.x = self.seed.next() * self.width;
                sprite.y = -radius_y;
                continue;
            }
            self.pending[index] = remaining;
            sprite.x = wrapped(x, self.width, radius_x);
            sprite.y = wrapped(y, self.height, radius_y);
        }
    }

    fn apply_stroke(&mut self, input: FrameInput, world: &World) -> Option<Gust> {
        let dt = input.seconds();
        let gust = if dt <= crate::motion::MAX_GAP.as_secs_f32() {
            input.cursor().and_then(Gust::new)
        } else {
            None
        };
        if let Some(stroke) = &gust
            && let Some(velocity) = stroke.sweep_velocity(dt)
        {
            self.profiles
                .sweep(world, velocity, |point| stroke.touches(point));
        }
        gust
    }

    fn wind(&mut self, dt: f32) -> f32 {
        self.wind_time = (self.wind_time + dt) % WIND_CYCLE_SECONDS;
        BREEZE_PX_PER_SEC * (self.wind_time * BREEZE_RAD_PER_SEC).sin()
            + RIPPLE_PX_PER_SEC * (self.wind_time * RIPPLE_RAD_PER_SEC).sin()
    }

    fn gust_release(&mut self, dt: f32, moving: bool) -> Option<f32> {
        if !moving && self.gust_left == 0.0 {
            return None;
        }
        if dt > crate::motion::MAX_GAP.as_secs_f32() {
            self.pending.fill([0.0; 2]);
            self.gust_left = 0.0;
            return None;
        }
        self.gust_left = if moving {
            GUST_SECONDS
        } else {
            self.gust_left - dt
        };
        if self.gust_left <= f32::EPSILON {
            self.gust_left = 0.0;
            return Some(1.0);
        }
        Some(1.0 - (-GUST_DECAY_PER_SEC * dt).exp())
    }

    /// Active airborne flakes in depth order without window deposits.
    #[must_use]
    pub fn flakes(&self) -> &[Sprite] {
        &self.sprites[..self.active]
    }

    fn rebuild(&mut self, world: &World) {
        self.output.clear();
        self.output = self.profiles.emit(world, std::mem::take(&mut self.output));
        self.output.reserve(MAX_FLAKES);
        if self.scale.to_bits() == 1.0_f32.to_bits() && self.opacity.to_bits() == 1.0_f32.to_bits()
        {
            self.output.append(&self.sprites[..self.active]);
            return;
        }
        self.output.extend(
            self.sprites[..self.active]
                .iter()
                .copied()
                .map(|mut sprite| {
                    sprite.radii = sprite.radii.map(|radius| radius * self.scale);
                    sprite.opacity *= self.opacity;
                    sprite
                }),
        );
    }

    #[must_use]
    /// Number of airborne particles, excluding drifts and fragments.
    pub fn sprite_count(&self) -> usize {
        self.active
    }
}

impl Interactive for Snow {
    fn drag(&mut self, world: &World, point: Option<[f32; 2]>) -> bool {
        self.profiles.mold(world, point)
    }

    fn release(&mut self, velocity: [f32; 2]) {
        self.profiles.toss(velocity);
    }
}
impl Effect for Snow {
    fn textures(&self) -> &'static [crate::Mask] {
        &crate::SNOW_MASKS
    }
    fn params(&self) -> &'static [crate::ParamSpec] {
        &parameters::CONTROLS
    }

    fn apply(&mut self, spec: crate::ParamSpec, value: i32) -> bool {
        let Some(control) = parameters::CONTROLS.iter().find(|c| c.key() == spec.key()) else {
            return false;
        };
        let value = control.normalize(value);
        match control.key() {
            "count" => {
                self.active = self.share.count(value.cast_unsigned() as usize);
                self.pending[self.active..].fill([0.0; 2]);
            }
            "speed" => self.speed = parameters::ratio(value),
            "size" => self.scale = parameters::ratio(value),
            "opacity" => self.opacity = parameters::ratio(value),
            "wind" => self.wind_strength = parameters::ratio(value),
            _ => return false,
        }
        true
    }

    fn on_windows(&mut self, world: &World) {
        self.profiles.sync(world);
        self.rebuild(world);
    }

    fn interactive(&mut self) -> Option<&mut dyn Interactive> {
        Some(self)
    }

    fn update(&mut self, input: FrameInput, world: &World) {
        let dt = input.seconds();
        self.advance(input, world);
        self.profiles.smooth(world, dt);
        self.rebuild(world);
    }

    fn headroom(&self) -> usize {
        MAX_FLAKES - self.active
    }

    fn sprites(&self) -> &[Sprite] {
        if self.output.as_slice().is_empty() {
            self.flakes()
        } else {
            self.output.as_slice()
        }
    }
}

/// Deterministic sequence shared by initialization and respawning.
#[derive(Clone, Copy)]
struct Samples(u32);

impl Samples {
    // Only the upper 24 bits survive the shift, so the conversion is exact.
    #[allow(clippy::cast_precision_loss)]
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}

fn wrapped(position: f32, extent: f32, radius: f32) -> f32 {
    let edge = extent + radius;
    if position > edge || position < -radius {
        (position + radius).rem_euclid(edge + radius) - radius
    } else {
        position
    }
}

struct FlakeMotion {
    gust: Option<Gust>,
    release: Option<f32>,
    dt: f32,
    wind: f32,
}

impl FlakeMotion {
    fn step(&self, sprite: Sprite, mut pending: [f32; 2]) -> ([f32; 2], [f32; 2]) {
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
