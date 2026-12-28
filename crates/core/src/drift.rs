use std::ops::Range;

use crate::{Edge, Sprite};

const CELL_WIDTH: u32 = 6;
const MAX_HEIGHT: f32 = 14.0;
const DEPOSIT_HEIGHT: f32 = 1.6;

pub struct Drift {
    width: u32,
    edge: Range<u32>,
    support: Range<i32>,
    pub(super) corner: i32,
    pub(super) phase: f32,
    y: f32,
    heights: Vec<f32>,
}

impl Drift {
    pub fn new(width: u32) -> Self {
        Self {
            width,
            edge: 0..0,
            support: 0..0,
            corner: 0,
            phase: 0.0,
            y: 0.0,
            heights: vec![0.0; width.div_ceil(CELL_WIDTH) as usize],
        }
    }

    /// Places the profile in overlay pixels, clearing it when its width changes.
    pub fn set_edge(&mut self, x: Range<i32>, y: i32) {
        let start = (x.start.max(0) as u32).min(self.width);
        let end = (x.end.max(0) as u32).clamp(start, self.width);
        if self.edge.len() != (start..end).len() {
            self.clear();
        }
        self.edge = start..end;
        self.support = x;
        self.y = y as f32;
    }

    pub fn clear(&mut self) {
        self.heights.fill(0.0);
    }

    pub fn max_sprites(&self) -> usize {
        self.heights.len()
    }

    pub(super) fn catch(&mut self, from: [f32; 2], to: [f32; 2]) -> bool {
        self.crossing(from, to)
            .is_some_and(|(_, x)| self.deposit(x))
    }

    pub(super) fn crossing(&self, from: [f32; 2], to: [f32; 2]) -> Option<(f32, f32)> {
        if self.edge.is_empty() {
            return None;
        }
        crate::world::crossing(self.y, from, to)
    }

    pub(super) fn covers_width(&self) -> bool {
        self.edge.len() == self.width as usize
    }

    pub(super) fn overflow(&self, x: f32, span: Range<i32>) -> Option<(f32, f32)> {
        let index = (x as u32).checked_sub(self.edge.start)? / CELL_WIDTH;
        let left = x - self.support.start as f32;
        let right = self.support.end as f32 - x;
        if *self.heights().get(index as usize)? < MAX_HEIGHT || left.min(right) > CELL_WIDTH as f32
        {
            return None;
        }
        if left <= right {
            return (span.start == self.support.start).then_some((span.start as f32 - 1.0, self.y));
        }
        (span.end == self.support.end).then_some((span.end as f32 + 1.0, self.y))
    }

    pub fn emit(&self, out: &mut Vec<Sprite>) {
        self.emit_span(self.edge.clone(), out);
    }

    pub fn emit_segment(&self, x: Range<i32>, out: &mut Vec<Sprite>) {
        let start = self.edge.start.max(x.start.max(0) as u32);
        let end = self.edge.end.min(x.end.max(0) as u32);
        self.emit_span(start..end, out);
    }

    fn emit_span(&self, span: Range<u32>, out: &mut Vec<Sprite>) {
        if span.is_empty() {
            return;
        }
        let first = ((span.start - self.edge.start) / CELL_WIDTH) as usize;
        let end_cell = (span.end - self.edge.start).div_ceil(CELL_WIDTH) as usize;
        let start = span.start as f32;
        let end = span.end as f32;
        for (offset, &height) in self.heights()[first..end_cell].iter().enumerate() {
            if height == 0.0 {
                continue;
            }
            let index = first + offset;
            let cell = self.edge.start + index as u32 * CELL_WIDTH;
            let limit = (cell + CELL_WIDTH).min(self.edge.end) as f32;
            let left = (cell as f32).max(start);
            let right = limit.min(end);
            let ends = [self.crest(index), self.crest(index + 1)];
            let profile = [left, right].map(|x| self.sample(index, x, ends));
            let height = profile[0].max(profile[1]);
            let radius_y = height * 0.5;
            out.push(Sprite {
                x: (left + right) * 0.5,
                y: self.y.max(height) - radius_y,
                radii: [(right - left) * 0.5, radius_y],
                opacity: 0.97,
                profile: Some(profile),
                inverted: self.y == 0.0,
                ..Sprite::default()
            });
        }
    }

    pub fn contains_snow(&self, [x, y]: [f32; 2]) -> bool {
        if !(self.edge.start as f32..self.edge.end as f32).contains(&x) {
            return false;
        }
        let index = ((x as u32 - self.edge.start) / CELL_WIDTH) as usize;
        if self.heights[index] <= 0.0 {
            return false;
        }
        let ends = [self.crest(index), self.crest(index + 1)];
        let height = self.sample(index, x, ends);
        let base = self.y.max(ends[0].max(ends[1]));
        let depth = if self.y == 0.0 { y } else { base - y };
        (0.0..height).contains(&depth)
    }

    fn sample(&self, index: usize, x: f32, [lo, hi]: [f32; 2]) -> f32 {
        let cell = self.edge.start + index as u32 * CELL_WIDTH;
        let limit = (cell + CELL_WIDTH).min(self.edge.end) as f32;
        if x == limit {
            hi
        } else {
            lo + (hi - lo) * ((x - cell as f32) / (limit - cell as f32))
        }
    }

    fn crest(&self, index: usize) -> f32 {
        let heights = self.heights();
        let left = heights[index.saturating_sub(1)];
        let right = heights[index.min(heights.len() - 1)];
        let phase = index as f32 + self.phase;
        let swell = 0.81
            + 0.10 * (phase * 0.37).sin()
            + 0.06 * (phase * 0.79 + 1.8).sin()
            + 0.03 * (phase * 1.15).sin();
        let mut height = (left + right) * 0.5 * swell;
        if self.corner > 0 {
            let x = (self.edge.start + index as u32 * CELL_WIDTH).min(self.edge.end) as f32;
            let inset = (x - self.support.start as f32).min(self.support.end as f32 - x);
            let taper = (inset / 20.0).clamp(0.0, 1.0);
            height *= taper * taper * (3.0 - 2.0 * taper);
        }
        if self.y > 0.0 {
            height.min(self.y)
        } else {
            height
        }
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

    /// Collects whole exposed cells along the track, measured in square pixels.
    pub fn collect(&mut self, span: Range<i32>, path: [f32; 2], capacity: f32) -> f32 {
        if !capacity.is_finite() || capacity <= 0.0 || !path.iter().all(|v| v.is_finite()) {
            return 0.0;
        }
        let [from, to] = path;
        let Some((first, last)) = self.path_cells(&span, path) else {
            return 0.0;
        };
        let mut area = 0.0;
        for offset in 0..=last - first {
            let i = if from <= to {
                first + offset
            } else {
                last - offset
            };
            let start = self.edge.start + i as u32 * CELL_WIDTH;
            let end = start.saturating_add(CELL_WIDTH).min(self.edge.end);
            if start < span.start.max(0) as u32 || end > span.end.max(0) as u32 || start >= end {
                continue;
            }
            let width = (end - start) as f32;
            let height = &mut self.heights[i];
            let take = (*height).min((capacity - area) / width);
            *height -= take;
            area += take * width;
            if area >= capacity {
                break;
            }
        }
        area
    }

    fn path_cells(&self, span: &Range<i32>, [from, to]: [f32; 2]) -> Option<(usize, usize)> {
        let left = from
            .min(to)
            .max(span.start as f32)
            .max(self.edge.start as f32);
        let right = from.max(to).min(span.end as f32).min(self.edge.end as f32);
        if left > right || left >= self.edge.end as f32 || left >= span.end as f32 {
            return None;
        }
        let index = |x: f32| ((x as u32 - self.edge.start) / CELL_WIDTH) as usize;

        let first = index(left);
        let last = index(right).min(self.heights().len().saturating_sub(1));
        if first > last || self.edge.is_empty() {
            return None;
        }
        Some((first, last))
    }

    pub(crate) fn pile(&mut self, span: Range<i32>, x: f32, area: f32) {
        let half_width = (area / MAX_HEIGHT).max(CELL_WIDTH as f32);
        let width = CELL_WIDTH as f32;
        let peak = (area / half_width).min(MAX_HEIGHT);
        let start = self.edge.start;
        let end = self.edge.end;
        let first = ((x - half_width - start as f32).max(0.0) / width) as usize;
        let last = ((x + half_width - start as f32).max(0.0) / width) as usize;
        let count = self.heights().len();
        for (i, height) in self.heights[..count]
            .iter_mut()
            .enumerate()
            .take(last + 1)
            .skip(first)
        {
            let left = start + i as u32 * CELL_WIDTH;
            let right = left.saturating_add(CELL_WIDTH).min(end);
            if (left as i32) < span.start || right as i32 > span.end {
                continue;
            }
            let center = (left as f32 + right as f32) * 0.5;
            let weight = (1.0 - (center - x).abs() / half_width).max(0.0);
            *height = (*height + peak * weight).min(MAX_HEIGHT);
        }
    }

    pub fn heights(&self) -> &[f32] {
        &self.heights[..self.edge.len().div_ceil(CELL_WIDTH as usize)]
    }

    pub(super) fn shake(&mut self, edge: &Edge, slots: usize, mut release: impl FnMut([f32; 2])) {
        let eligible =
            |[x, _]: [f32; 2], height| height >= DEPOSIT_HEIGHT && edge.segment_at(x).is_some();
        self.shed(
            slots,
            |point, height, _| eligible(point, height),
            |position, height| {
                release(position);
                *height *= 0.75;
            },
        );
    }

    pub(super) fn sweep(
        &mut self,
        edge: &Edge,
        slots: usize,
        touches: impl Fn([f32; 2]) -> bool,
        mut release: impl FnMut([f32; 2], f32),
    ) {
        let hit = |point: [f32; 2], height, cell: Range<u32>| {
            if height < 0.5 || !touches(point) {
                return false;
            }
            edge.segment_at(point[0])
                .is_some_and(|span| span.start <= cell.start as i32 && span.end >= cell.end as i32)
        };
        self.shed(slots, hit, |point, height| {
            release(point, std::mem::take(height));
        });
    }

    pub(super) fn collapse(
        &mut self,
        exposed: &[Range<i32>],
        slots: usize,
        mut release: impl FnMut([f32; 2], f32),
    ) {
        let visible = |[x, _]: [f32; 2], height| {
            height > 0.0 && crate::world::segment_at(exposed, x).is_some()
        };
        self.shed(
            slots,
            |point, height, _| visible(point, height),
            |position, height| release(position, *height),
        );
    }

    fn shed(
        &mut self,
        slots: usize,
        eligible: impl Fn([f32; 2], f32, Range<u32>) -> bool,
        mut release: impl FnMut([f32; 2], &mut f32),
    ) {
        let end = self.edge.end;
        let centers = self.edge.clone().step_by(CELL_WIDTH as usize).map(|left| {
            let right = left.saturating_add(CELL_WIDTH).min(end);
            ((left as f32 + right as f32) * 0.5, left..right)
        });
        let position = |x, height: f32| [x, self.y.max(height) - height * 0.5];
        let available = centers
            .clone()
            .zip(&self.heights)
            .filter(|((x, cell), h)| eligible(position(*x, **h), **h, cell.clone()))
            .count();
        let budget = slots.min(available);
        if budget == 0 {
            return;
        }
        let mut balance = available / 2;
        for ((x, cell), height) in centers.zip(&mut self.heights) {
            let point = position(x, *height);
            if !eligible(point, *height, cell) {
                continue;
            }
            // Spread a limited burst across the whole exposed profile.
            balance += budget;
            if balance >= available {
                balance -= available;
                release(point, height);
            }
        }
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
