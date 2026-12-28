#![warn(missing_docs)]
//! Windows overlay, window tracking, input sampling and message dispatch.

mod console;
mod overlay;
pub use console::{prepare_output, show_error};
mod window_snapshot;
mod window_tracker;
mod window_visibility;

pub use overlay::{
    MoldKey, Overlay, OverlayError, SessionEnd, cursor_position, manually_paused, mold_key, wait,
    with_overlays,
};
pub use window_snapshot::WindowBounds;
pub use window_tracker::WindowTracker;
