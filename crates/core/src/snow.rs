const PARTICLE_COUNT: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub opacity: f32,
}

pub struct Snow {
    sprites: [Sprite; PARTICLE_COUNT],
    width: f32,
    height: f32,
    wind_time: f32,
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
                radius: radius * (0.8 + 0.4 * unit_sample(&mut seed)),
                opacity: opacity * (0.82 + 0.18 * unit_sample(&mut seed)),
            }
        });
        Self {
            sprites,
            width,
            height,
            wind_time: 0.0,
        }
    }

    pub fn update(&mut self, dt: f32) {
        if dt <= 0.0 || !dt.is_finite() {
            return;
        }

        let dt = dt.min(0.05);
        self.wind_time = (self.wind_time + dt) % (std::f32::consts::TAU * 8.0);
        let wind = 10.0 * (self.wind_time * 0.25).sin() + 5.0 * (self.wind_time * 0.875).sin();
        for sprite in &mut self.sprites {
            let dx = wind * sprite.radius * 0.58 * dt;
            let dy = (13.0 + 15.0 * sprite.radius) * dt;
            sprite.x = wrapped(sprite.x + dx, self.width, sprite.radius);
            sprite.y = wrapped(sprite.y + dy, self.height, sprite.radius);
        }
    }

    pub fn emit(&self, out: &mut Vec<Sprite>) {
        out.extend_from_slice(&self.sprites);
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
