#![forbid(unsafe_code)]

//! Симуляция эффектов и общие типы сцены.

mod drift;
mod snow;
mod sprite;
mod window;
mod window_drifts;
mod world;
pub use world::{Edge, World};

pub use drift::Drift;
pub use snow::Snow;
pub use sprite::{Region, Sprite};
pub use window::{Rect, Window};
pub use window_drifts::WindowDrifts;
