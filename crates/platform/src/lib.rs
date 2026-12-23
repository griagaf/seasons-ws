//! Окна, мониторы, системные события и трей Windows.

mod active_window;
mod overlay;
mod window_snapshot;
mod window_tracker;

pub use active_window::{ActiveEdge, ActiveWindowId};
pub use overlay::{Overlay, OverlayError, with_overlay};
pub use window_snapshot::WindowBounds;
pub use window_tracker::WindowTracker;
