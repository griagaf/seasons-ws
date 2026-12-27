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
