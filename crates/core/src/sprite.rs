#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Region {
    #[default]
    Flake,
    Drop,
    Leaf,
    Light,
    Snowball,
}

impl Region {
    pub const COUNT: usize = Self::Snowball as usize + 1;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    /// Clockwise rotation in radians in screen coordinates.
    pub rotation: f32,
    pub region: Region,
    /// Straight RGB, with independent linear alpha in opacity.
    pub tint: [u8; 3],
    pub x: f32,
    pub y: f32,
    pub radii: [f32; 2],
    pub opacity: f32,
    /// Crest heights in pixels above the lower left and right corners, or None for an atlas sprite.
    pub profile: Option<[f32; 2]>,
    pub inverted: bool,
}

impl Default for Sprite {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            radii: [0.0; 2],
            rotation: 0.0,
            region: Region::Flake,
            tint: [255; 3],
            opacity: 1.0,
            profile: None,
            inverted: false,
        }
    }
}

impl Sprite {
    /// Atlas quad centered in overlay pixels with nonnegative horizontal and vertical radii.
    pub fn new(region: Region, [x, y]: [f32; 2], radii: [f32; 2]) -> Self {
        Self {
            x,
            y,
            region,
            radii: radii.map(|v| v.max(0.0)),
            ..Self::default()
        }
    }

    /// Sets the straight RGB channels and clamps opacity to the unit interval.
    pub fn painted(self, tint: [u8; 3], opacity: f32) -> Self {
        Self {
            tint,
            opacity: if opacity.is_finite() {
                opacity.clamp(0.0, 1.0)
            } else {
                0.0
            },
            ..self
        }
    }

    /// Clockwise rotation in radians, with zero used for invalid angles.
    pub fn rotated(self, rotation: f32) -> Self {
        Self {
            rotation: if rotation.is_finite() { rotation } else { 0.0 },
            ..self
        }
    }

    /// Returns a copy offset by a displacement in local physical pixels.
    pub fn translated(self, [dx, dy]: [f32; 2]) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
    }

    /// Sets the endpoint heights in pixels and the direction toward the support.
    pub fn strip(self, profile: [f32; 2], inverted: bool) -> Self {
        Self {
            profile: Some(profile),
            inverted,
            ..self
        }
    }
}
