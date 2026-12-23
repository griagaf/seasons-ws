#![forbid(unsafe_code)]

//! Симуляция эффектов и общие типы сцены.

mod drift;
mod snow;

pub use drift::Drift;
pub use snow::{Snow, Sprite};
