use std::ops::Range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Window {
    pub id: usize,
    pub corner: i32,
    pub bounds: Rect,
}

impl Rect {
    pub(super) fn top_edge(self, [width, height]: [i32; 2]) -> Range<i32> {
        let edge = self.left.max(0)..self.right.min(width);
        if self.bottom <= self.top || !(0..height).contains(&self.top) || edge.is_empty() {
            return 0..0;
        }
        edge
    }
}

impl Window {
    /// Physical support before monitor clipping or occlusion.
    pub fn support(self) -> Range<i32> {
        let inset = self.corner.max(0);
        self.bounds.left.saturating_add(inset)..self.bounds.right.saturating_sub(inset)
    }

    /// Replaces the output with visible intervals. All rectangles are overlay-local pixels.
    pub fn exposed_top(self, size: [i32; 2], front: &[Self], out: &mut Vec<Range<i32>>) {
        out.clear();
        let support = self.support();
        let clip = self.bounds.top_edge(size);
        let edge = support.start.max(clip.start)..support.end.min(clip.end);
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
