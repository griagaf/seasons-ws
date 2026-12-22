//! Окна, мониторы, системные события и трей Windows.

mod overlay;

pub use overlay::{Overlay, OverlayError, run_overlay, with_overlay};
