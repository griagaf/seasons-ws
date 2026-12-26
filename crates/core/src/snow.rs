use crate::{Drift, Effect, Sprite, WindowDrifts, World, window_drifts::Profiles};

const PARTICLE_COUNT: usize = 1000;

pub struct Snow {
    sprites: [Sprite; PARTICLE_COUNT],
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
                0 => (1.1, 0.26),
                1 => (1.8, 0.38),
                _ => (2.7, 0.54),
            };
            Sprite {
                x: unit_sample(&mut seed) * width,
                y: unit_sample(&mut seed) * height,
                radii: [radius * (0.8 + 0.4 * unit_sample(&mut seed)); 2],
                opacity: opacity * (0.82 + 0.18 * unit_sample(&mut seed)),
                profile: None,
                ..Sprite::default()
            }
        });
        Self {
            sprites,
            width,
            height,
            wind_time: 0.0,
            seed,
            profiles: Profiles::new(),
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.advance(dt, |_, _, _| false);
    }

    pub fn update_with_drift(&mut self, dt: f32, drift: &mut Drift) {
        self.advance(dt, |_, from, to| {
            drift.catch(from, to) && !drift.covers_width()
        });
        drift.smooth(dt);
    }

    pub fn update_with_windows(&mut self, dt: f32, windows: &mut WindowDrifts) {
        self.advance(dt, |_, from, to| windows.settle(from, to));
        windows.drifts.smooth(&windows.world, dt);
    }

    fn advance(
        &mut self,
        dt: f32,
        mut settle: impl FnMut(&mut Profiles, [f32; 2], [f32; 2]) -> bool,
    ) {
        if dt <= 0.0 || !dt.is_finite() {
            return;
        }

        let dt = dt.min(0.05);
        self.wind_time = (self.wind_time + dt) % (std::f32::consts::TAU * 8.0);
        let wind = 10.0 * (self.wind_time * 0.25).sin() + 5.0 * (self.wind_time * 0.875).sin();
        for sprite in &mut self.sprites {
            let [radius_x, radius_y] = sprite.radii;
            let dx = wind * radius_x * 0.58 * dt;
            let dy = (13.0 + 15.0 * radius_y) * dt;
            let x = sprite.x + dx;
            let y = sprite.y + dy;
            if settle(
                &mut self.profiles,
                [sprite.x, sprite.y + radius_y],
                [x, y + radius_y],
            ) {
                sprite.x = unit_sample(&mut self.seed) * self.width;
                sprite.y = -radius_y;
                continue;
            }
            sprite.x = wrapped(x, self.width, radius_x);
            sprite.y = wrapped(y, self.height, radius_y);
        }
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

    fn update(&mut self, dt: f32, world: &World) {
        self.advance(dt, |profiles, from, to| profiles.settle(world, from, to));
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
