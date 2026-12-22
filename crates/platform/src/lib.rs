//! Окна, мониторы, системные события и трей Windows.

mod active_window;
mod overlay;

pub use active_window::{ActiveEdge, ActiveWindowId};
pub use overlay::{Overlay, OverlayError, with_overlay};
