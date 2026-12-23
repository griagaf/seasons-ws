use std::ops::Range;

const CELL_WIDTH: u32 = 6;
const MAX_HEIGHT: f32 = 14.0;
const DEPOSIT_HEIGHT: f32 = 1.6;

pub struct Drift {
    width: u32,
    edge: Range<u32>,
    heights: Vec<f32>,
}

impl Drift {
    pub fn new(width: u32) -> Self {
        Self {
            width,
            edge: 0..0,
            heights: vec![0.0; width.div_ceil(CELL_WIDTH) as usize],
        }
    }

    /// Places the profile in overlay pixels, clearing it when its width changes.
    pub fn set_edge(&mut self, x: Range<i32>, _y: i32) {
        let start = (x.start.max(0) as u32).min(self.width);
        let end = (x.end.max(0) as u32).clamp(start, self.width);
        if self.edge.len() != (start..end).len() {
            self.heights.fill(0.0);
        }
        self.edge = start..end;
    }

    /// Returns true on contact, including when the cell has reached its height limit.
    pub fn deposit(&mut self, x: f32) -> bool {
        if !(f64::from(self.edge.start)..f64::from(self.edge.end)).contains(&f64::from(x)) {
            return false;
        }
        let index = (x as u32 - self.edge.start) / CELL_WIDTH;
        let height = &mut self.heights[index as usize];
        *height = (*height + DEPOSIT_HEIGHT).min(MAX_HEIGHT);
        true
    }

    pub fn heights(&self) -> &[f32] {
        &self.heights[..self.edge.len().div_ceil(CELL_WIDTH as usize)]
    }

    pub fn smooth(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let count = self.heights().len();
        let weight = (dt * 5.0).min(0.25);
        let mut left = self.heights.first().copied().unwrap_or_default();
        for index in 0..count {
            let center = self.heights[index];
            let right = self.heights[(index + 1).min(count - 1)];
            self.heights[index] = center + weight * (left + right - 2.0 * center);
            left = center;
        }
    }
}
