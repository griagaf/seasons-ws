#![warn(missing_docs)]
//! Windows overlay, window tracking, input sampling and message dispatch.

mod console;
mod language;
pub use language::{labels, russian};
mod startup;
pub use startup::set_autostart;
mod overlay;
pub use console::{prepare_output, show_error};
mod window_snapshot;
mod window_tracker;
mod window_visibility;

pub use overlay::{
    Instance, MoldKey, Overlay, OverlayError, Panel, Placement, Row, SessionEnd, cursor_position,
    mold_key, panel_request, paused, replace_pause, startup_request, wait, with_overlays,
};
pub use window_snapshot::WindowBounds;
pub use window_tracker::WindowTracker;
