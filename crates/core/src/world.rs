use crate::pixels::Pixels;
use std::{ops::Range, time::Duration};

use crate::{CursorPath, Motion, Window, motion};

pub struct Edge {
    pub(crate) window: Window,
    exposed: crate::window::Spans,
    pub(crate) free: [bool; 2],
}

impl Edge {
    /// Window supporting this edge, including its physical rectangle.
    #[must_use]
    pub fn window(&self) -> Window {
        self.window
    }
    /// Visible half-open spans in overlay-local pixels.
    #[must_use]
    pub fn spans(&self) -> &[Range<i32>] {
        self.exposed.as_slice()
    }
    /// Whether the left and right ends can shed material.
    #[must_use]
    pub fn free_ends(&self) -> [bool; 2] {
        self.free
    }

    /// Returns the fraction, contact X and exposed span for a downward crossing.
    #[must_use]
    pub fn crossing(&self, from: [f32; 2], to: [f32; 2]) -> Option<(f32, f32, Range<i32>)> {
        let (fraction, x) = crossing(self.window.bounds.top.px(), from, to)?;
        Some((fraction, x, self.segment_at(x)?))
    }

    #[must_use]
    pub fn segment_at(&self, x: f32) -> Option<Range<i32>> {
        segment_at(self.exposed.as_slice(), x)
    }
}

pub(super) fn segment_at(spans: &[Range<i32>], x: f32) -> Option<Range<i32>> {
    spans
        .iter()
        .find(|span| (f64::from(span.start)..f64::from(span.end)).contains(&f64::from(x)))
        .cloned()
}

pub struct World {
    pub(crate) cursor: Option<CursorPath>,
    size: [u32; 2],
    windows: Vec<Window>,
    tracks: motion::Tracks,
    edges: Vec<Edge>,
}

impl World {
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            cursor: None,
            size: [width, height],
            windows: Vec::new(),
            tracks: motion::Tracks::default(),
            edges: Vec::new(),
        }
    }

    #[must_use]
    pub fn cursor(&self) -> Option<CursorPath> {
        self.cursor
    }

    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    #[must_use]
    pub fn windows(&self) -> &[Window] {
        &self.windows
    }

    #[must_use]
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    #[must_use]
    pub fn motion(&self, id: usize) -> Option<Motion> {
        let index = self.windows.iter().position(|window| window.id == id)?;
        self.tracks.get(index)
    }

    /// Time since the start of the session, shared by every screen.
    pub fn sync_at(&mut self, snapshot: impl IntoIterator<Item = Window>, time: Duration) {
        self.windows.clear();
        self.windows.extend(snapshot);
        let windows = &self.windows;
        self.tracks.sync(windows, time);
        let size = self.size.map(crate::pixels::extent);
        let mut used = 0;
        for (index, window) in windows.iter().enumerate() {
            let support = window.support();
            let clip = window.bounds.top_edge(size);
            if support.start.max(clip.start) >= support.end.min(clip.end) {
                continue;
            }
            if self.edges.len() == used {
                self.edges.push(Edge {
                    window: *window,
                    exposed: crate::window::Spans::default(),
                    free: [false; 2],
                });
            }
            let edge = &mut self.edges[used];
            edge.window = *window;
            edge.free = [support.start, support.end].map(|end| {
                (1..size[0]).contains(&end)
                    && !windows[..index].iter().any(|front| {
                        let rect = front.bounds;
                        (rect.top..rect.bottom).contains(&window.bounds.top)
                            && (rect.left..=rect.right).contains(&end)
                    })
            });
            edge.exposed.update(*window, size, &windows[..index]);
            used += 1;
        }
        self.edges.truncate(used);
    }
}

pub(super) fn crossing(y: f32, from: [f32; 2], to: [f32; 2]) -> Option<(f32, f32)> {
    let contact_y = y.max(1.0);
    if !(from[1] < contact_y && to[1] >= contact_y) {
        return None;
    }
    let fraction = (contact_y - from[1]) / (to[1] - from[1]);
    Some((fraction, from[0] + (to[0] - from[0]) * fraction))
}
