//! Окна, мониторы, системные события и трей Windows.

mod active_window;
mod overlay;
mod window_snapshot;

pub use active_window::{ActiveEdge, ActiveWindowId};
pub use overlay::{Overlay, OverlayError, with_overlay};
pub use window_snapshot::WindowBounds;
