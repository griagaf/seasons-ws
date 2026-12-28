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
    /// Number of packed atlas layers.
    pub const COUNT: usize = Self::Snowball as usize + 1;
}

/// Textured, rotatable atlas quad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quad {
    rotation: f32,
    region: Region,
}

impl Quad {
    /// Clockwise angle in radians.
    #[must_use]
    pub fn rotation(self) -> f32 {
        self.rotation
    }
    /// Texture identifier.
    #[must_use]
    pub fn region(self) -> Region {
        self.region
    }
}

/// Tapered strip with one height per end and a baseline direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crest {
    heights: [f32; 2],
    inverted: bool,
}

impl Crest {
    /// Endpoints in physical pixels above the support.
    #[must_use]
    pub fn heights(self) -> [f32; 2] {
        self.heights
    }
    /// True if the support is above the strip.
    #[must_use]
    pub fn inverted(self) -> bool {
        self.inverted
    }
}

/// Mutually exclusive local shapes sharing placement and paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Primitive {
    /// Rotatable textured rectangle.
    Atlas(Quad),
    /// Height-interpolated segment.
    Strip(Crest),
}

impl Default for Primitive {
    fn default() -> Self {
        Self::Atlas(Quad::default())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
/// One local textured quad or one segment of a snow profile.
pub struct Sprite {
    pub(crate) primitive: Primitive,
    /// Straight RGB, with independent linear alpha in opacity.
    pub(crate) tint: [u8; 3],
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) radii: [f32; 2],
    pub(crate) opacity: f32,
}

impl Default for Sprite {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            radii: [0.0; 2],
            primitive: Primitive::default(),
            tint: [255; 3],
            opacity: 1.0,
        }
    }
}

impl Sprite {
    /// Returns shape-specific data without interpreting unused fields.
    #[must_use]
    pub fn primitive(self) -> Primitive {
        self.primitive
    }
    /// Atlas quad centered in overlay pixels with nonnegative horizontal and vertical radii.
    #[must_use]
    pub fn new(region: Region, [x, y]: [f32; 2], radii: [f32; 2]) -> Self {
        Self {
            x: finite(x),
            y: finite(y),
            primitive: Primitive::Atlas(Quad {
                region,
                rotation: 0.0,
            }),
            radii: radii.map(|v| finite(v).max(0.0)),
            ..Self::default()
        }
    }

    /// Sets the straight RGB channels and clamps opacity to the unit interval.
    #[must_use]
    pub fn painted(self, tint: [u8; 3], opacity: f32) -> Self {
        Self {
            tint,
            opacity: finite(opacity).clamp(0.0, 1.0),
            ..self
        }
    }

    /// Clockwise rotation in radians, with zero used for invalid angles.
    #[must_use]
    pub fn rotated(self, rotation: f32) -> Self {
        match self.primitive {
            Primitive::Atlas(quad) => Self {
                primitive: Primitive::Atlas(Quad {
                    rotation: finite(rotation),
                    ..quad
                }),
                ..self
            },
            Primitive::Strip(_) => self,
        }
    }
    /// Returns a copy offset by a displacement in local physical pixels.
    #[must_use]
    pub fn translated(self, [dx, dy]: [f32; 2]) -> Self {
        Self {
            x: finite(self.x + dx),
            y: finite(self.y + dy),
            ..self
        }
    }
    /// Sets the endpoint heights in pixels and the direction toward the support.
    #[must_use]
    pub fn strip(self, profile: [f32; 2], inverted: bool) -> Self {
        Self {
            primitive: Primitive::Strip(Crest {
                heights: profile.map(|v| finite(v).max(0.0)),
                inverted,
            }),
            ..self
        }
    }
    /// Clockwise angle in radians.
    #[must_use]
    pub fn rotation(&self) -> f32 {
        match self.primitive {
            Primitive::Atlas(q) => q.rotation(),
            Primitive::Strip(_) => 0.0,
        }
    }
    /// Mask identifier for atlas sampling.
    #[must_use]
    pub fn region(&self) -> Region {
        match self.primitive {
            Primitive::Atlas(q) => q.region(),
            Primitive::Strip(_) => Region::default(),
        }
    }
    /// Straight sRGB bytes in RGB order.
    #[must_use]
    pub fn tint(&self) -> [u8; 3] {
        self.tint
    }
    /// Straight alpha in the unit interval.
    #[must_use]
    pub fn opacity(&self) -> f32 {
        self.opacity
    }
    /// Endpoint heights above the baseline in physical pixels, if this is a strip.
    #[must_use]
    pub fn profile(&self) -> Option<[f32; 2]> {
        match self.primitive {
            Primitive::Atlas(_) => None,
            Primitive::Strip(c) => Some(c.heights()),
        }
    }
    /// Whether the strip extends downward from a top support.
    #[must_use]
    pub fn inverted(&self) -> bool {
        matches!(self.primitive,Primitive::Strip(c) if c.inverted())
    }
}

impl Sprite {
    /// Horizontal center in local physical pixels.
    #[must_use]
    pub fn x(&self) -> f32 {
        self.x
    }
    /// Vertical center in local physical pixels.
    #[must_use]
    pub fn y(&self) -> f32 {
        self.y
    }
    /// Half width and height in local physical pixels.
    #[must_use]
    pub fn radii(&self) -> [f32; 2] {
        self.radii
    }
}

fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

// Non-finite inputs must collapse to exactly zero in the GPU payload.
#[allow(clippy::float_cmp)]
#[test]
fn invalid_geometry_cannot_reach_the_vertex_buffer_through_the_public_api() {
    let sprite = Sprite::new(
        Region::default(),
        [f32::NAN, f32::INFINITY],
        [-2.0, f32::INFINITY],
    )
    .painted([0; 3], f32::NAN)
    .translated([1.0, f32::NAN]);
    assert_eq!([sprite.x(), sprite.y()], [1.0, 0.0]);
    assert_eq!(sprite.radii(), [0.0; 2]);
    assert_eq!(sprite.opacity(), 0.0);
}

/// Reusable insertion-ordered geometry for one scene frame.
#[derive(Default, Debug, PartialEq)]
pub(crate) struct SpriteBuffer(Vec<Sprite>);

impl SpriteBuffer {
    /// Reserves storage for the specified number of instances.
    pub fn with_capacity(capacity: usize) -> Self {
        Self(Vec::with_capacity(capacity))
    }

    /// Takes the underlying vector for independent post-processing.
    #[cfg(test)]
    pub fn into_vec(self) -> Vec<Sprite> {
        self.0
    }

    /// Appends a quad after all previous geometry in this frame.
    pub fn push(&mut self, sprite: Sprite) {
        self.0.push(sprite);
    }

    /// Returns the packed scene order without transferring ownership.
    pub fn as_slice(&self) -> &[Sprite] {
        &self.0
    }

    /// Starts a new frame while keeping the high-water allocation.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Adds an already contiguous group without allocating an intermediate vector.
    pub fn append(&mut self, sprites: &[Sprite]) {
        self.0.extend_from_slice(sprites);
    }
}

impl Extend<Sprite> for SpriteBuffer {
    fn extend<T: IntoIterator<Item = Sprite>>(&mut self, items: T) {
        self.0.extend(items);
    }
}
