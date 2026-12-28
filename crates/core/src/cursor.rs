use crate::motion::MAX_GAP;
use crate::pixels::Pixels;

/// One frame of motion in local physical pixels, paired with the frame's dt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorPath {
    pub(crate) from: [f32; 2],
    pub(crate) to: [f32; 2],
}

#[derive(Default)]
/// Tracks consecutive desktop samples and discards long or interrupted paths.
pub struct Cursor {
    previous: Option<[i32; 2]>,
}

impl Cursor {
    /// Returns motion in physical pixels for a positive step of at most 100 ms.
    pub fn sample(&mut self, position: Option<[i32; 2]>, dt: f32) -> Option<CursorPath> {
        let from = std::mem::replace(&mut self.previous, position)?;
        let to = position?;
        if from == to || dt <= 0.0 || dt > MAX_GAP.as_secs_f32() || !dt.is_finite() {
            return None;
        }
        Some(CursorPath {
            from: from.map(Pixels::px),
            to: to.map(Pixels::px),
        })
    }
}

impl CursorPath {
    /// Returns a path in physical pixels, or None for a non-finite endpoint.
    pub fn new(from: [f32; 2], to: [f32; 2]) -> Option<Self> {
        from.into_iter()
            .chain(to)
            .all(f32::is_finite)
            .then_some(Self { from, to })
    }

    /// Start of the segment, in pixels relative to the current origin.
    #[must_use]
    pub fn from(self) -> [f32; 2] {
        self.from
    }

    /// End of the segment in the same coordinate system.
    #[must_use]
    pub fn to(self) -> [f32; 2] {
        self.to
    }

    #[must_use]
    /// Subtracts the monitor origin once, preserving signed coordinates across seams.
    pub fn relative_to(self, [left, top]: [i32; 2]) -> Self {
        let local = |[x, y]: [f32; 2]| [x - left.px(), y - top.px()];
        Self {
            from: local(self.from),
            to: local(self.to),
        }
    }
}
