#![warn(missing_docs)]
#![forbid(unsafe_code)]

//! Pure effect simulation and monitor-local scene geometry.

mod cursor;
mod drift;
mod effect;
pub mod gesture;
mod masks;
mod motion;
mod params;
mod pixels;
mod snow;
mod sprite;
mod sprite_buffer;
mod window;
mod window_drifts;
mod world;
pub use world::{Edge, World};

pub use cursor::{Cursor, CursorPath};
use drift::SnowProfile;
pub use effect::{Effect, Effects, FrameInput, Interactive};
pub use masks::{Mask, Region, SNOW_MASKS};
pub use motion::Motion;
pub use params::ParamSpec;
pub use snow::Snow;
pub use sprite::{Crest, Primitive, Quad, Sprite};
use sprite_buffer::SpriteBuffer;
pub use window::{Rect, Window};
#[cfg(test)]
use window_drifts::fixture::WindowDrifts;

/// Assembles the default scene for a monitor measured in physical pixels.
///
/// # Examples
/// ```
/// use seasons_core::default_scene;
/// let mut scene=default_scene(640,480);
/// scene.frame(1.0/60.0,None);
/// assert!(!scene.sprites().is_empty());
/// ```
#[must_use]
pub fn default_scene(width: u32, height: u32) -> Effects {
    Effects::new(width, height, vec![Box::new(Snow::new(width, height))])
}
