use crate::pixels::Pixels;
use crate::{Effect, FrameInput, Interactive, Sprite, World, window_drifts::WindowSnow};

mod gust;
mod motion;
mod parameters;
mod population;
mod seed;
#[cfg(test)]
mod sweep_tests;

use gust::Gust;
use motion::FlakeMotion;

const MAX_STEP_SECONDS: f32 = 0.05;
const WIND_CYCLE_SECONDS: f32 = std::f32::consts::TAU * 8.0;
const BREEZE_PX_PER_SEC: f32 = 10.0;
const BREEZE_RAD_PER_SEC: f32 = 0.25;
const RIPPLE_PX_PER_SEC: f32 = 5.0;
const RIPPLE_RAD_PER_SEC: f32 = 0.875;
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
    seed: seed::Samples,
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
        let (sprites, respawn_seed) = seed::population(width, height);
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
            sprite.x = motion::wrapped(x, self.width, radius_x);
            sprite.y = motion::wrapped(y, self.height, radius_y);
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
        self.configure(spec, value)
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
