use std::time::Duration;

use crate::{Rect, Window};

pub(crate) const MAX_GAP: Duration = Duration::from_millis(100);

/// Motion at the current snapshot in physical pixels and seconds (right, down).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub(crate) velocity: [f32; 2],
    pub(crate) acceleration: [f32; 2],
}

impl Motion {
    /// Constructs a measurement, rejecting non-finite pixel rates.
    pub fn new(velocity: [f32; 2], acceleration: [f32; 2]) -> Option<Self> {
        velocity
            .into_iter()
            .chain(acceleration)
            .all(f32::is_finite)
            .then_some(Self {
                velocity,
                acceleration,
            })
    }

    /// Screen velocity in physical pixels per second.
    #[must_use]
    pub fn velocity(self) -> [f32; 2] {
        self.velocity
    }
    /// Acceleration in physical pixels per second squared.
    #[must_use]
    pub fn acceleration(self) -> [f32; 2] {
        self.acceleration
    }
}

struct Track {
    id: usize,
    bounds: Rect,
    time: Duration,
    previous: Option<(Duration, [f32; 2])>,
    motion: Motion,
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

    // A delta spans at most two signed 32-bit endpoints. Divide at f64 precision
    // before rounding once to the continuous velocities used by the simulation.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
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

/// Reuses measurements across Z-order changes, dropping missing handles at each snapshot.
#[derive(Default)]
pub(super) struct Tracks(Vec<Track>);

impl Tracks {
    pub fn get(&self, index: usize) -> Option<Motion> {
        self.0.get(index).map(|track| track.motion)
    }
    pub fn sync(&mut self, windows: &[Window], time: Duration) {
        for (index, &window) in windows.iter().enumerate() {
            if let Some(offset) = self.0[index..].iter().position(|t| t.id == window.id) {
                self.0.swap(index, index + offset);
                self.0[index].sample(window, time);
            } else {
                let last = self.0.len();
                self.0.push(Track::new(window, time));
                self.0.swap(index, last);
            }
        }
        self.0.truncate(windows.len());
    }
}
