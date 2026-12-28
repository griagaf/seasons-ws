//! Coverage functions declared by the simulation rather than the graphics backend.

/// Stable seven-bit slot and one shading flag, packed into the existing material byte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Region(u8);
/// Procedural texture declaration. Sampling happens only when building an atlas.
#[derive(Clone, Copy)]
pub struct Mask {
    region: Region,
    sample: fn([f32; 2]) -> u8,
}

impl Mask {
    /// Declares an R8 texture. The sampler receives normalized coordinates from -1 to 1.
    #[must_use]
    pub const fn new(region: Region, sample: fn([f32; 2]) -> u8) -> Self {
        Self { region, sample }
    }
    /// Stable layer and sampling mode associated with this mask.
    #[must_use]
    pub fn region(&self) -> Region {
        self.region
    }
    /// Returns linear coverage or a signed distance with boundary at byte 128.
    #[must_use]
    pub fn sample(&self, point: [f32; 2]) -> u8 {
        (self.sample)(point)
    }
}

impl Region {
    /// Constructs a mask identifier, reserving the high bit for distance shading.
    #[must_use]
    pub const fn new(slot: u8, shaded: bool) -> Option<Self> {
        if slot >= 128 {
            return None;
        }
        Some(Self(if shaded { slot | 128 } else { slot }))
    }
    /// Physical layer in the R8 array.
    #[must_use]
    pub const fn slot(self) -> u8 {
        self.0 & 127
    }
    /// Material byte for upload, including the distance flag.
    #[must_use]
    pub const fn packed(self) -> u8 {
        self.0
    }
    /// Soft disk used for small airborne points.
    pub const FLAKE: Self = Self(0);
    /// Tapered droplet silhouette.
    pub const DROP: Self = Self(1);
    /// Pointed leaf silhouette.
    pub const LEAF: Self = Self(2);
    /// Soft radial point of light.
    pub const LIGHT: Self = Self(3);
    /// Irregular rounded distance field.
    pub const SNOWBALL: Self = Self(128 | 4);
    /// Default mask bank, in upload order.
    pub const BUILTINS: [Self; 5] = [
        Self::FLAKE,
        Self::DROP,
        Self::LEAF,
        Self::LIGHT,
        Self::SNOWBALL,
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
            Region::FLAKE => (x.hypot(y), 0.75),
            Region::DROP => (x.hypot(y) - y * 0.22 + 0.24, 0.18),
            Region::LEAF => (x.abs() + y * y, 0.16),
            Region::LIGHT => (x.hypot(y), 0.28),
            Region::SNOWBALL => {
                let a = y.atan2(x);
                let curve = 0.016 * (3.0 * a + 0.4).sin() + 0.009 * (5.0 * a - 0.7).cos();
                // Store signed distance with the boundary at 0.5 for screen-space smoothing.
                let distance = 0.96 + curve - Self::DISTANCE_SCALE * x.hypot(y);
                return unorm(0.5 + 2.0 * distance);
            }
            _ => return 0,
        };
        let falloff = ((0.95 - distance) / softness).clamp(0.0, 1.0);
        let alpha = falloff * falloff * (3.0 - 2.0 * falloff);
        unorm(alpha)
    }
}

/// Local atlas entries declared by the snow layer at device creation.
pub static SNOW_MASKS: [Mask; 2] = [
    Mask::new(Region::FLAKE, |p| Region::FLAKE.sample(p)),
    Mask::new(Region::SNOWBALL, |p| Region::SNOWBALL.sample(p)),
];

pub(crate) static POINTER_MASK: Mask = Mask::new(Region::LIGHT, |p| Region::LIGHT.sample(p));

#[test]
fn material_handles_keep_the_mode_outside_the_array_index() {
    assert_eq!(Region::new(128, false), None);
    for slot in 0..=127 {
        let flat = Region::new(slot, false).expect("seven bits");
        let relief = Region::new(slot, true).expect("seven bits");
        assert_eq!(flat.slot(), relief.slot());
        assert_eq!(relief.packed(), flat.packed() | 128);
    }
}

#[cfg(test)]
#[test]
fn dense_snow_has_a_continuous_round_outline_with_a_small_variation() {
    const SIDE: usize = 32;
    let texel_center = |i: usize| {
        let local = f32::from(u16::try_from(i).expect("sample coordinate"));
        (local + 0.5) * 2.0 / 32.0 - 1.0
    };
    let mask: [u8; SIDE * SIDE] = std::array::from_fn(|i| {
        SNOW_MASKS[1].sample([texel_center(i % SIDE), texel_center(i / SIDE)])
    });
    let p = |v: usize| texel_center(v) * Region::DISTANCE_SCALE;
    let mut min_radius = 1.0_f32;
    let mut max_radius = 0.0_f32;
    for (i, &sample) in mask.iter().enumerate() {
        let r = p(i % SIDE).hypot(p(i / SIDE));
        if r < 0.68 {
            assert_eq!(sample, 255);
        }
        if r > 1.24 {
            assert_eq!(sample, 0);
        }
        if r < 0.93 {
            assert!(sample > 127);
        }
        if r > 0.99 {
            assert!(sample < 128);
        }
        if (1..255).contains(&sample) {
            let radius = r + (f32::from(sample) / 255.0 - 0.5) * 0.5;
            min_radius = min_radius.min(radius);
            max_radius = max_radius.max(radius);
        }
    }
    assert!((0.03..0.055).contains(&(max_radius - min_radius)));
}
