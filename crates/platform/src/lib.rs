//! Окна, мониторы, системные события и трей Windows.

mod overlay;
mod window_snapshot;
mod window_tracker;
mod window_visibility;

pub use overlay::{Overlay, OverlayError, with_overlay};
pub use window_snapshot::WindowBounds;
pub use window_tracker::WindowTracker;
pub use window_visibility::{ActiveEdge, ActiveWindowId};
