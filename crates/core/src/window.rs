use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Half-open physical pixel bounds in overlay-local coordinates.
pub struct Rect {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
/// Identity and geometry of one supporting window at a snapshot time.
pub struct Window {
    pub(crate) id: usize,
    pub(crate) corner: i32,
    pub(crate) bounds: Rect,
}

impl Rect {
    /// Half-open local pixel bounds. Empty and inverted rectangles expose no edge.
    #[must_use]
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Top row in physical pixels, increasing downwards.
    #[must_use]
    pub fn top(self) -> i32 {
        self.top
    }
    /// Exclusive bottom row in physical pixels.
    #[must_use]
    pub fn bottom(self) -> i32 {
        self.bottom
    }
    /// Left column in physical pixels, increasing rightwards.
    #[must_use]
    pub fn left(self) -> i32 {
        self.left
    }
    /// Exclusive right column in physical pixels.
    #[must_use]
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
    #[must_use]
    pub fn new(id: usize, bounds: Rect, corner: i32) -> Self {
        Self {
            id,
            bounds,
            corner: corner.max(0),
        }
    }

    /// Stable identifier for the lifetime of the window.
    #[must_use]
    pub fn id(self) -> usize {
        self.id
    }
    /// Local rectangle before clipping and occlusion.
    #[must_use]
    pub fn bounds(self) -> Rect {
        self.bounds
    }
    /// Corner inset in physical pixels.
    #[must_use]
    pub fn corner(self) -> i32 {
        self.corner
    }

    /// Physical support before monitor clipping or occlusion.
    #[must_use]
    pub fn support(self) -> Range<i32> {
        let inset = self.corner.max(0);
        self.bounds.left.saturating_add(inset)..self.bounds.right.saturating_sub(inset)
    }

    fn clipped_support(self, size: [i32; 2]) -> Range<i32> {
        let support = self.support();
        let clip = self.bounds.top_edge(size);
        support.start.max(clip.start)..support.end.min(clip.end)
    }
}
/// Reusable list of exposed segments on an upper edge in overlay pixels.
#[derive(Default)]
pub(crate) struct Spans(Vec<Range<i32>>);
impl Spans {
    /// Borrows the sorted half-open spans after clipping to the screen.
    pub fn as_slice(&self) -> &[Range<i32>] {
        &self.0
    }

    /// Recomputes the visible intervals of the support behind nearer windows.
    pub fn update(&mut self, source: Window, size: [i32; 2], front: &[Window]) {
        self.0.clear();
        let edge = source.clipped_support(size);
        if edge.is_empty() {
            return;
        }
        self.0.push(edge);
        for window in front {
            let rect = window.bounds;
            if (rect.top..rect.bottom).contains(&source.bounds.top) && rect.left < rect.right {
                self.subtract(rect.left..rect.right);
            }
        }
        self.0.sort_unstable_by_key(|range| range.start);
    }
    fn subtract(&mut self, cover: Range<i32>) {
        for index in (0..self.0.len()).rev() {
            let span = &self.0[index];
            let left = span.start..span.end.min(cover.start);
            let right = span.start.max(cover.end)..span.end;
            if right.is_empty() && left.is_empty() {
                self.0.swap_remove(index);
            } else if left.is_empty() {
                self.0[index] = right;
            } else {
                self.0[index] = left;
                if !right.is_empty() {
                    self.0.push(right);
                }
            }
        }
    }
}
