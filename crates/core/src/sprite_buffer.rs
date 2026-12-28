//! Reusable geometry storage local to a single simulation layer.

use crate::Sprite;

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

    /// Keeps room for the maximum number of additional control-driven sprites.
    pub fn reserve(&mut self, additional: usize) {
        self.0.reserve(additional);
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
