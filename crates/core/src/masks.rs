//! Coverage functions declared by the simulation rather than the graphics backend.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
/// Mask layer selected by a textured primitive.
pub enum Region {
    #[default]
    /// Soft circular mask.
    Flake,
    /// Tapered droplet silhouette.
    Drop,
    /// Pointed leaf silhouette.
    Leaf,
    /// Soft radial point of light.
    Light,
    /// Signed distance to a rounded irregular edge.
    Snowball,
}

impl Region {
    /// Returns the array slot and a high bit for padded distance-field shading.
    #[must_use]
    pub const fn packed(self) -> u8 {
        if matches!(self, Self::Snowball) {
            self as u8 | 128
        } else {
            self as u8
        }
    }

    /// Default mask bank, in upload order.
    pub const BUILTINS: [Self; 5] = [
        Self::Flake,
        Self::Drop,
        Self::Leaf,
        Self::Light,
        Self::Snowball,
    ];
}

/// R8 stores a normalized byte. Rounding a clamped finite sample stays in 0..=255.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn unorm(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

// Matches the padded snowball quad in the vertex shader.
impl Region {
    /// Padding for shaded distance masks to fit the antialiased boundary.
    pub const DISTANCE_SCALE: f32 = 1.25;

    /// Evaluates this mask at a point in the square from -1 to 1.
    #[must_use]
    pub fn sample(self, [x, y]: [f32; 2]) -> u8 {
        let (distance, softness) = match self {
            Region::Flake => (x.hypot(y), 0.75),
            Region::Drop => (x.hypot(y) - y * 0.22 + 0.24, 0.18),
            Region::Leaf => (x.abs() + y * y, 0.16),
            Region::Light => (x.hypot(y), 0.28),
            Region::Snowball => {
                let a = y.atan2(x);
                let curve = 0.016 * (3.0 * a + 0.4).sin() + 0.009 * (5.0 * a - 0.7).cos();
                // Store signed distance with the boundary at 0.5 for screen-space smoothing.
                let distance = 0.96 + curve - Self::DISTANCE_SCALE * x.hypot(y);
                return unorm(0.5 + 2.0 * distance);
            }
        };
        let falloff = ((0.95 - distance) / softness).clamp(0.0, 1.0);
        let alpha = falloff * falloff * (3.0 - 2.0 * falloff);
        unorm(alpha)
    }
}
