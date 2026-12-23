#![forbid(unsafe_code)]

//! Симуляция эффектов и общие типы сцены.

mod drift;
mod snow;
mod window;

pub use drift::Drift;
pub use snow::{Snow, Sprite};
pub use window::{Rect, Window};
