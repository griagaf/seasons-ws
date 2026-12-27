use crate::{Drift, Effect, Sprite, WindowDrifts, World, window_drifts::Profiles};

mod gust;
#[cfg(test)]
mod sweep_tests;

use gust::Gust;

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
            let (radius, opacity) = match index % 3 {
                0 => (1.1, 0.32),
                1 => (1.8, 0.48),
                _ => (2.7, 0.68),
            };
            Sprite {
                x: unit_sample(&mut seed) * width,
                y: unit_sample(&mut seed) * height,
                radii: [radius * (0.8 + 0.4 * unit_sample(&mut seed)); 2],
                tint: [[218, 233, 251], [232, 244, 255], [249, 252, 255]][index % 3],
                opacity: opacity * (0.82 + 0.18 * unit_sample(&mut seed)),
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

        let gust = match &support {
            Support::Scene(world) if dt <= crate::motion::MAX_GAP.as_secs_f32() => {
                world.cursor().and_then(Gust::new)
            }
            _ => None,
        };
        if let (Support::Scene(world), Some(stroke)) = (&support, &gust)
            && let Some(velocity) = stroke.sweep_velocity(dt)
        {
            self.profiles
                .sweep(world, velocity, |point| stroke.touches(point));
        }
        let release = self.gust_release(dt, gust.is_some());
        let dt = dt.min(0.05);
        self.wind_time = (self.wind_time + dt) % (std::f32::consts::TAU * 8.0);
        let wind = 10.0 * (self.wind_time * 0.25).sin() + 5.0 * (self.wind_time * 0.875).sin();
        for (index, sprite) in self.sprites.iter_mut().enumerate() {
            let [radius_x, radius_y] = sprite.radii;
            let dx = wind * radius_x * 0.58 * dt;
            let dy = (13.0 + 15.0 * radius_y) * dt;
            let pending = &mut self.pending[index];
            if let Some(gust) = &gust {
                gust.push(sprite, pending);
            }
            let [gx, gy] = release.map_or([0.0; 2], |r| gust::drift(pending, r));
            let x = sprite.x + dx + gx;
            let y = sprite.y + dy + gy;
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
                *pending = [0.0; 2];
                sprite.x = unit_sample(&mut self.seed) * self.width;
                sprite.y = -radius_y;
                continue;
            }
            sprite.x = wrapped(x, self.width, radius_x);
            sprite.y = wrapped(y, self.height, radius_y);
        }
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
        self.gust_left = if moving { 0.5 } else { self.gust_left - dt };
        if self.gust_left <= f32::EPSILON {
            self.gust_left = 0.0;
            return Some(1.0);
        }
        Some(1.0 - (-12.0 * dt).exp())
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
