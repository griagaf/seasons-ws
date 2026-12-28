use crate::motion::MAX_GAP;

/// One frame of motion in local physical pixels, paired with the frame's dt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CursorPath {
    pub(crate) from: [f32; 2],
    pub(crate) to: [f32; 2],
}

#[derive(Default)]
pub struct Cursor {
    previous: Option<[i32; 2]>,
}

impl Cursor {
    pub fn sample(&mut self, position: Option<[i32; 2]>, dt: f32) -> Option<CursorPath> {
        let from = std::mem::replace(&mut self.previous, position)?;
        let to = position?;
        if from == to || dt <= 0.0 || dt > MAX_GAP.as_secs_f32() || !dt.is_finite() {
            return None;
        }
        Some(CursorPath {
            from: from.map(|v| v as f32),
            to: to.map(|v| v as f32),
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
    pub fn from(self) -> [f32; 2] {
        self.from
    }

    /// End of the segment in the same coordinate system.
    pub fn to(self) -> [f32; 2] {
        self.to
    }

    pub fn relative_to(self, [left, top]: [i32; 2]) -> Self {
        let local = |[x, y]: [f32; 2]| [x - left as f32, y - top as f32];
        Self {
            from: local(self.from),
            to: local(self.to),
        }
    }
}
