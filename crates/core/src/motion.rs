use std::time::Duration;

use crate::{Rect, Window};

pub(crate) const MAX_GAP: Duration = Duration::from_millis(100);

/// Motion at the current snapshot in physical pixels and seconds (right, down).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub velocity: [f32; 2],
    pub acceleration: [f32; 2],
}

pub(super) struct Track {
    id: usize,
    bounds: Rect,
    time: Duration,
    previous: Option<(Duration, [f32; 2])>,
    pub motion: Motion,
}

impl Track {
    fn new(window: Window, time: Duration) -> Self {
        Self {
            id: window.id,
            bounds: window.bounds,
            time,
            previous: None,
            motion: Motion::default(),
        }
    }

    fn sample(&mut self, window: Window, time: Duration) {
        let mut next = Self::new(window, time);
        let dt = time.saturating_sub(self.time);
        let delta = |new: i32, old: i32| i64::from(new) - i64::from(old);
        let dx = delta(next.bounds.left, self.bounds.left);
        let dy = delta(next.bounds.top, self.bounds.top);
        let resized = dx != delta(next.bounds.right, self.bounds.right)
            || dy != delta(next.bounds.bottom, self.bounds.bottom);
        if dt.is_zero() || dt > MAX_GAP || resized {
            *self = next;
            return;
        }
        // A Z-order change should not split another window's movement interval.
        if dx == 0 && dy == 0 {
            self.motion = Motion::default();
            return;
        }
        for (axis, distance) in [dx, dy].into_iter().enumerate() {
            let velocity = (distance as f64 / dt.as_secs_f64()) as f32;
            next.motion.velocity[axis] = velocity;
            if let Some((interval, previous)) = self.previous {
                // Each velocity is the mean over its sampling interval.
                let separation = (dt + interval).as_secs_f64() * 0.5;
                next.motion.acceleration[axis] =
                    (f64::from(velocity - previous[axis]) / separation) as f32;
            }
        }
        next.previous = Some((dt, next.motion.velocity));
        *self = next;
    }
}

pub(super) fn sync(tracks: &mut Vec<Track>, windows: &[Window], time: Duration) {
    for (index, &window) in windows.iter().enumerate() {
        if let Some(offset) = tracks[index..].iter().position(|t| t.id == window.id) {
            tracks.swap(index, index + offset);
            tracks[index].sample(window, time);
        } else {
            let last = tracks.len();
            tracks.push(Track::new(window, time));
            tracks.swap(index, last);
        }
    }
    tracks.truncate(windows.len());
}
