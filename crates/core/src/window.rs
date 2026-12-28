use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rect {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Window {
    pub(crate) id: usize,
    pub(crate) corner: i32,
    pub(crate) bounds: Rect,
}

impl Rect {
    /// Half-open local pixel bounds. Empty and inverted rectangles expose no edge.
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Top row in physical pixels, increasing downwards.
    pub fn top(self) -> i32 {
        self.top
    }
    /// Exclusive bottom row in physical pixels.
    pub fn bottom(self) -> i32 {
        self.bottom
    }
    /// Left column in physical pixels, increasing rightwards.
    pub fn left(self) -> i32 {
        self.left
    }
    /// Exclusive right column in physical pixels.
    pub fn right(self) -> i32 {
        self.right
    }

    pub(super) fn top_edge(self, [width, height]: [i32; 2]) -> Range<i32> {
        let edge = self.left.max(0)..self.right.min(width);
        if self.bottom <= self.top || !(0..height).contains(&self.top) || edge.is_empty() {
            return 0..0;
        }
        edge
    }
}

impl Window {
    /// Constructs one snapshot with a nonnegative corner inset in physical pixels.
    pub fn new(id: usize, bounds: Rect, corner: i32) -> Self {
        Self {
            id,
            bounds,
            corner: corner.max(0),
        }
    }

    /// Stable identifier for the lifetime of the window.
    pub fn id(self) -> usize {
        self.id
    }
    /// Local rectangle before clipping and occlusion.
    pub fn bounds(self) -> Rect {
        self.bounds
    }
    /// Corner inset in physical pixels.
    pub fn corner(self) -> i32 {
        self.corner
    }

    /// Physical support before monitor clipping or occlusion.
    pub fn support(self) -> Range<i32> {
        let inset = self.corner.max(0);
        self.bounds.left.saturating_add(inset)..self.bounds.right.saturating_sub(inset)
    }

    fn clipped_support(self, size: [i32; 2]) -> Range<i32> {
        let support = self.support();
        let clip = self.bounds.top_edge(size);
        support.start.max(clip.start)..support.end.min(clip.end)
    }

    /// Replaces the output with visible intervals. All rectangles are overlay-local pixels.
    pub fn exposed_top(self, size: [i32; 2], front: &[Self], out: &mut Vec<Range<i32>>) {
        out.clear();
        let edge = self.clipped_support(size);
        if edge.is_empty() {
            return;
        }
        out.push(edge);
        for window in front {
            let rect = window.bounds;
            if (rect.top..rect.bottom).contains(&self.bounds.top) && rect.left < rect.right {
                subtract(out, rect.left..rect.right);
            }
        }
        out.sort_unstable_by_key(|range| range.start);
    }
}

fn subtract(spans: &mut Vec<Range<i32>>, cover: Range<i32>) {
    for index in (0..spans.len()).rev() {
        let span = &spans[index];
        let left = span.start..span.end.min(cover.start);
        let right = span.start.max(cover.end)..span.end;
        if right.is_empty() && left.is_empty() {
            spans.swap_remove(index);
        } else if left.is_empty() {
            spans[index] = right;
        } else {
            spans[index] = left;
            if !right.is_empty() {
                spans.push(right);
            }
        }
    }
}
