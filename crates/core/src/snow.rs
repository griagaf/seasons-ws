use crate::{Drift, Effect, Sprite, WindowDrifts, World, window_drifts::Profiles};

mod gust;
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

const PARTICLE_COUNT: usize = 1000;
const WINDOW_FLAKES: usize = PARTICLE_COUNT / 4;

enum Support<'a> {
    Air,
    Single(&'a mut Drift),
    Windows(&'a mut WindowDrifts),
    Scene(&'a World),
}

pub struct Snow {
    sprites: [Sprite; PARTICLE_COUNT],
    pending: [[f32; 2]; PARTICLE_COUNT],
    gust_left: f32,
    width: f32,
    height: f32,
    wind_time: f32,
    seed: u32,
    profiles: Profiles,
}

impl Snow {
    pub fn new(width: u32, height: u32) -> Self {
        let width = width.max(1) as f32;
        let height = height.max(1) as f32;
        let mut seed = 0x85e2_31d5;
        let sprites = std::array::from_fn(|index| {
            let (radius, opacity, tint) = LAYERS[index % LAYERS.len()];
            Sprite {
                x: unit_sample(&mut seed) * width,
                y: unit_sample(&mut seed) * height,
                radii: [radius * (RADIUS_MIN_RATIO + RADIUS_VARIATION * unit_sample(&mut seed)); 2],
                tint,
                opacity: opacity * (OPACITY_MIN_RATIO + OPACITY_VARIATION * unit_sample(&mut seed)),
                profile: None,
                ..Sprite::default()
            }
        });
        Self {
            sprites,
            pending: [[0.0; 2]; PARTICLE_COUNT],
            gust_left: 0.0,
            width,
            height,
            wind_time: 0.0,
            seed,
            profiles: Profiles::new(),
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.advance(dt, Support::Air);
    }

    pub fn update_with_drift(&mut self, dt: f32, drift: &mut Drift) {
        self.advance(dt, Support::Single(drift));
        drift.smooth(dt);
    }

    pub fn update_with_windows(&mut self, dt: f32, windows: &mut WindowDrifts) {
        self.advance(dt, Support::Windows(windows));
        windows.drifts.smooth(&windows.world, dt);
    }

    fn advance(&mut self, dt: f32, mut support: Support<'_>) {
        if dt <= 0.0 || !dt.is_finite() {
            return;
        }

        let gust = self.apply_stroke(dt, &support);
        let release = self.gust_release(dt, gust.is_some());
        let dt = dt.min(MAX_STEP_SECONDS);
        let motion = FlakeMotion {
            gust,
            release,
            dt,
            wind: self.wind(dt),
        };
        for (index, sprite) in self.sprites.iter_mut().enumerate() {
            let ([x, y], remaining) = motion.step(*sprite, self.pending[index]);
            let [radius_x, radius_y] = sprite.radii;
            let from = [sprite.x, sprite.y + radius_y];
            let to = [x, y + radius_y];
            let respawn = match &mut support {
                Support::Air => false,
                Support::Single(drift) => drift.catch(from, to) && !drift.covers_width(),
                _ if index >= WINDOW_FLAKES => false,
                _ if y > self.height + radius_y => true,
                Support::Windows(windows) => windows.settle(from, to),
                Support::Scene(world) => self.profiles.settle(world, from, to),
            };
            if respawn {
                self.pending[index] = [0.0; 2];
                sprite.x = unit_sample(&mut self.seed) * self.width;
                sprite.y = -radius_y;
                continue;
            }
            self.pending[index] = remaining;
            sprite.x = wrapped(x, self.width, radius_x);
            sprite.y = wrapped(y, self.height, radius_y);
        }
    }

    fn apply_stroke(&mut self, dt: f32, support: &Support<'_>) -> Option<Gust> {
        let gust = match support {
            Support::Scene(world) if dt <= crate::motion::MAX_GAP.as_secs_f32() => {
                world.cursor().and_then(Gust::new)
            }
            _ => None,
        };
        if let (Support::Scene(world), Some(stroke)) = (support, &gust)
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

    pub fn emit(&self, out: &mut Vec<Sprite>) {
        out.extend_from_slice(&self.sprites);
    }

    pub fn sprite_count(&self) -> usize {
        self.sprites.len()
    }
}

impl Effect for Snow {
    fn on_windows(&mut self, world: &World) {
        self.profiles.sync(world);
    }

    fn mold(&mut self, world: &World, point: Option<[f32; 2]>) -> bool {
        self.profiles.mold(world, point)
    }

    fn toss(&mut self, velocity: [f32; 2]) {
        self.profiles.toss(velocity);
    }

    fn update(&mut self, dt: f32, world: &World) {
        self.advance(dt, Support::Scene(world));
        self.profiles.smooth(world, dt);
    }

    fn emit(&self, world: &World, out: &mut Vec<Sprite>) {
        self.profiles.emit(world, out);
        self.emit(out);
    }
}

fn unit_sample(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 8) as f32 / 16_777_216.0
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
            gust.push(&sprite, &mut pending);
        }
        let [gx, gy] = self
            .release
            .map_or([0.0; 2], |r| gust::drift(&mut pending, r));
        let x = sprite.x + dx + gx;
        let y = sprite.y + dy + gy;
        ([x, y], pending)
    }
}
