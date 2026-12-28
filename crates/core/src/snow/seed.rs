//! Reproducible base appearance and positions before any user scaling.

use super::{MAX_FLAKES, PARTICLE_COUNT, Sprite};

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

pub(super) fn population(width: f32, height: f32) -> (Vec<Sprite>, Samples) {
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
    (sprites, respawn_seed)
}

/// Deterministic sequence shared by initialization and respawning.
#[derive(Clone, Copy)]
pub(super) struct Samples(u32);

impl Samples {
    // Only the upper 24 bits survive the shift, so the conversion is exact.
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }
}
