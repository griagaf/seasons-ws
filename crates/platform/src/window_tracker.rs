use std::time::{Duration, Instant};

use crate::{Overlay, OverlayError, WindowBounds, window_snapshot::WindowScan};

const SCAN_INTERVAL: Duration = Duration::from_secs(1);

/// Caches window bounds on the overlay thread.
pub struct WindowTracker<'a> {
    overlay: &'a Overlay<'a>,
    scan: WindowScan,
    current: Vec<WindowBounds>,
    pending: Vec<WindowBounds>,
    next_scan: Instant,
    initialized: bool,
}

impl<'a> WindowTracker<'a> {
    pub fn new(overlay: &'a Overlay<'a>) -> Result<Self, OverlayError> {
        Ok(Self {
            overlay,
            scan: WindowScan::default(),
            current: Vec::new(),
            pending: Vec::new(),
            next_scan: Instant::now(),
            initialized: false,
        })
    }

    /// Returns the initial or changed snapshot. An interrupted scan keeps the previous one.
    pub fn refresh(&mut self) -> Result<Option<&[WindowBounds]>, OverlayError> {
        let now = Instant::now();
        if now < self.next_scan {
            return Ok(None);
        }
        if !self
            .overlay
            .window_bounds(&mut self.scan, &mut self.pending)?
        {
            self.next_scan = now + SCAN_INTERVAL;
            return Ok(None);
        }
        let initial = !self.initialized;
        self.initialized = true;
        self.next_scan = now + SCAN_INTERVAL;
        if !initial && self.current == self.pending {
            return Ok(None);
        }
        std::mem::swap(&mut self.current, &mut self.pending);
        Ok(Some(&self.current))
    }
}
