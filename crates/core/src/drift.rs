use crate::pixels::{self, Pixels};
use std::ops::Range;

use crate::{Edge, Sprite};

const CELL_WIDTH: u32 = 6;
const MAX_HEIGHT: f32 = 14.0;
const DEPOSIT_HEIGHT: f32 = 1.6;

/// Height samples in physical pixels along one supporting edge.
pub(crate) struct SnowProfile {
    width: u32,
    edge: Range<u32>,
    support: Range<i32>,
    pub(super) corner: i32,
    pub(super) phase: f32,
    y: f32,
    heights: Vec<f32>,
}

impl SnowProfile {
    pub(crate) fn new(width: u32) -> Self {
        Self {
            width,
            edge: 0..0,
            support: 0..0,
            corner: 0,
            phase: 0.0,
            y: 0.0,
            heights: vec![0.0; pixels::index(width.div_ceil(CELL_WIDTH))],
        }
    }

    /// Places the profile in overlay pixels, clearing it when its width changes.
    pub(crate) fn set_edge(&mut self, x: Range<i32>, y: i32) {
        let start = (pixels::clipped(x.start)).min(self.width);
        let end = (pixels::clipped(x.end)).clamp(start, self.width);
        if self.edge.len() != (start..end).len() {
            self.clear();
        }
        self.edge = start..end;
        self.support = x;
        self.y = y.px();
    }

    pub(crate) fn clear(&mut self) {
        self.heights.fill(0.0);
    }

    #[cfg(test)]
    pub(crate) fn max_sprites(&self) -> usize {
        self.heights.len()
    }

    pub(super) fn covers_width(&self) -> bool {
        self.edge.len() == pixels::index(self.width)
    }

    pub(super) fn overflow(&self, x: f32, span: Range<i32>) -> Option<(f32, f32)> {
        let index = (pixels::column(x)).checked_sub(self.edge.start)? / CELL_WIDTH;
        let left = x - self.support.start.px();
        let right = self.support.end.px() - x;
        if *self.heights().get(pixels::index(index))? < MAX_HEIGHT
            || left.min(right) > CELL_WIDTH.px()
        {
            return None;
        }
        if left <= right {
            return (span.start == self.support.start).then_some((span.start.px() - 1.0, self.y));
        }
        (span.end == self.support.end).then_some((span.end.px() + 1.0, self.y))
    }

    #[cfg(test)]
    pub(crate) fn emit(&self, out: crate::SpriteBuffer) -> crate::SpriteBuffer {
        self.emit_span(self.edge.clone(), out)
    }

    pub(crate) fn emit_segment(
        &self,
        x: Range<i32>,
        out: crate::SpriteBuffer,
    ) -> crate::SpriteBuffer {
        let start = self.edge.start.max(pixels::clipped(x.start));
        let end = self.edge.end.min(pixels::clipped(x.end));
        self.emit_span(start..end, out)
    }

    fn emit_span(&self, span: Range<u32>, mut out: crate::SpriteBuffer) -> crate::SpriteBuffer {
        if span.is_empty() {
            return out;
        }
        let first = pixels::index((span.start - self.edge.start) / CELL_WIDTH);
        let end_cell = pixels::index((span.end - self.edge.start).div_ceil(CELL_WIDTH));
        let start = span.start.px();
        let end = span.end.px();
        for (offset, &height) in self.heights()[first..end_cell].iter().enumerate() {
            if height == 0.0 {
                continue;
            }
            let index = first + offset;
            let cell = self.edge.start + pixels::cell_offset(index) * CELL_WIDTH;
            let limit = (cell + CELL_WIDTH).min(self.edge.end).px();
            let left = (cell.px()).max(start);
            let right = limit.min(end);
            let ends = [self.crest(index), self.crest(index + 1)];
            let profile = [left, right].map(|x| self.sample(index, x, ends));
            let height = profile[0].max(profile[1]);
            let radius_y = height * 0.5;
            out.push(
                Sprite {
                    x: left.midpoint(right),
                    y: self.y.max(height) - radius_y,
                    radii: [(right - left) * 0.5, radius_y],
                    opacity: 0.97,

                    ..Sprite::default()
                }
                .strip(profile, self.y == 0.0),
            );
        }
        out
    }

    pub(crate) fn contains_snow(&self, [x, y]: [f32; 2]) -> bool {
        if !(self.edge.start.px()..self.edge.end.px()).contains(&x) {
            return false;
        }
        let index = pixels::index((pixels::column(x) - self.edge.start) / CELL_WIDTH);
        if self.heights[index] <= 0.0 {
            return false;
        }
        let ends = [self.crest(index), self.crest(index + 1)];
        let height = self.sample(index, x, ends);
        let base = self.y.max(ends[0].max(ends[1]));
        let depth = if self.y == 0.0 { y } else { base - y };
        (0.0..height).contains(&depth)
    }

    // Only the exact cell boundary must select the adjacent sample.
    #[allow(clippy::float_cmp)]
    fn sample(&self, index: usize, x: f32, [lo, hi]: [f32; 2]) -> f32 {
        let cell = self.edge.start + pixels::cell_offset(index) * CELL_WIDTH;
        let limit = (cell + CELL_WIDTH).min(self.edge.end).px();
        if x == limit {
            hi
        } else {
            lo + (hi - lo) * ((x - cell.px()) / (limit - cell.px()))
        }
    }

    fn crest(&self, index: usize) -> f32 {
        let heights = self.heights();
        let left = heights[index.saturating_sub(1)];
        let right = heights[index.min(heights.len() - 1)];
        let phase = pixels::cell_offset(index).px() + self.phase;
        let swell = 0.81
            + 0.10 * (phase * 0.37).sin()
            + 0.06 * (phase * 0.79 + 1.8).sin()
            + 0.03 * (phase * 1.15).sin();
        let mut height = left.midpoint(right) * swell;
        if self.corner > 0 {
            let x = (self.edge.start + pixels::cell_offset(index) * CELL_WIDTH)
                .min(self.edge.end)
                .px();
            let inset = (x - self.support.start.px()).min(self.support.end.px() - x);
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
    pub(crate) fn deposit(&mut self, x: f32) -> bool {
        if !(f64::from(self.edge.start)..f64::from(self.edge.end)).contains(&f64::from(x)) {
            return false;
        }
        let index = (pixels::column(x) - self.edge.start) / CELL_WIDTH;
        let height = &mut self.heights[pixels::index(index)];
        *height = (*height + DEPOSIT_HEIGHT).min(MAX_HEIGHT);
        true
    }

    /// Collects whole exposed cells along the track, measured in square pixels.
    pub(crate) fn collect(&mut self, span: Range<i32>, path: [f32; 2], capacity: f32) -> f32 {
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
            let start = self.edge.start + pixels::cell_offset(i) * CELL_WIDTH;
            let end = start.saturating_add(CELL_WIDTH).min(self.edge.end);
            if start < pixels::clipped(span.start)
                || end > pixels::clipped(span.end)
                || start >= end
            {
                continue;
            }
            let width = (end - start).px();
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
        let left = from.min(to).max(span.start.px()).max(self.edge.start.px());
        let right = from.max(to).min(span.end.px()).min(self.edge.end.px());
        if left > right || left >= self.edge.end.px() || left >= span.end.px() {
            return None;
        }
        let index = |x: f32| pixels::index((pixels::column(x) - self.edge.start) / CELL_WIDTH);

        let first = index(left);
        let last = index(right).min(self.heights().len().saturating_sub(1));
        if first > last || self.edge.is_empty() {
            return None;
        }
        Some((first, last))
    }

    pub(crate) fn pile(&mut self, span: Range<i32>, x: f32, area: f32) {
        let half_width = (area / MAX_HEIGHT).max(CELL_WIDTH.px());
        let width = CELL_WIDTH.px();
        let peak = (area / half_width).min(MAX_HEIGHT);
        let start = self.edge.start;
        let end = self.edge.end;
        let first = pixels::index(pixels::column(
            (x - half_width - start.px()).max(0.0) / width,
        ));
        let last = pixels::index(pixels::column(
            (x + half_width - start.px()).max(0.0) / width,
        ));
        let count = self.heights().len();
        for (i, height) in self.heights[..count]
            .iter_mut()
            .enumerate()
            .take(last + 1)
            .skip(first)
        {
            let left = start + pixels::cell_offset(i) * CELL_WIDTH;
            let right = left.saturating_add(CELL_WIDTH).min(end);
            if (pixels::extent(left)) < span.start || pixels::extent(right) > span.end {
                continue;
            }
            let center = left.px().midpoint(right.px());
            let weight = (1.0 - (center - x).abs() / half_width).max(0.0);
            *height = (*height + peak * weight).min(MAX_HEIGHT);
        }
    }

    pub(crate) fn heights(&self) -> &[f32] {
        &self.heights[..self.edge.len().div_ceil(pixels::index(CELL_WIDTH))]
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
            edge.segment_at(point[0]).is_some_and(|span| {
                span.start <= pixels::extent(cell.start) && span.end >= pixels::extent(cell.end)
            })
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
        let centers = self
            .edge
            .clone()
            .step_by(pixels::index(CELL_WIDTH))
            .map(|left| {
                let right = left.saturating_add(CELL_WIDTH).min(end);
                (left.px().midpoint(right.px()), left..right)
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

    pub(crate) fn smooth(&mut self, dt: f32) {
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

#[cfg(test)]
mod tests;
