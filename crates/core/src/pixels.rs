//! Pixel conversion at the boundary between monitor geometry and continuous motion.

/// Local widget extents fit the signed desktop coordinate range.
pub(crate) fn extent(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Clip negative coordinates before indexing the visible profile.
pub(crate) fn clipped(value: i32) -> u32 {
    u32::try_from(value).unwrap_or_default()
}

/// Windows targets have at least 32 address bits, so every pixel offset fits.
pub(crate) fn index(offset: u32) -> usize {
    usize::try_from(offset).unwrap_or(usize::MAX)
}

/// Round down to the containing pixel. Rust saturates at the unsigned bounds.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn column(x: f32) -> u32 {
    x as u32
}

/// Cell indices come from a profile allocated for a u32 monitor width.
pub(crate) fn cell_offset(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

/// Physical screen coordinates remain exact throughout the range of a 24-bit mantissa.
pub(crate) trait Pixels {
    /// Converts the coordinate or extent to the renderer's pixel scale.
    fn px(self) -> f32;
}

impl Pixels for i32 {
    #[allow(clippy::cast_precision_loss)]
    fn px(self) -> f32 {
        self as f32
    }
}

impl Pixels for u32 {
    #[allow(clippy::cast_precision_loss)]
    fn px(self) -> f32 {
        self as f32
    }
}

#[cfg(test)]
mod tests {
    use super::{cell_offset, clipped, column, extent, index};
    #[test]
    fn edges_saturate_before_indexing() {
        assert_eq!(extent(u32::MAX), i32::MAX);
        assert_eq!(clipped(-5), 0);
        assert_eq!(column(-0.2), 0);
        assert_eq!(column(6.99), 6);
        assert_eq!(column(f32::NAN), 0);
        assert_eq!(index(cell_offset(3)), 3);
    }
}
