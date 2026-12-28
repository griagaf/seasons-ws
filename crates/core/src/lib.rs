#![warn(missing_docs)]
#![forbid(unsafe_code)]

//! Pure effect simulation and monitor-local scene geometry.

mod cursor;
mod drift;
mod effect;
mod motion;
mod pixels;
mod snow;
mod sprite;
mod window;
mod window_drifts;
mod world;
pub use world::{Edge, World};

pub use cursor::{Cursor, CursorPath};
use drift::SnowProfile;
pub use effect::{Effect, Effects};
pub use motion::Motion;
pub use snow::Snow;
use sprite::SpriteBuffer;
pub use sprite::{Region, Sprite};
pub use window::{Rect, Window};
#[cfg(test)]
use window_drifts::fixture::WindowDrifts;
