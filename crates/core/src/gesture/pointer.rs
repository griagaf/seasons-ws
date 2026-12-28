//! Per-desktop pointer history shared by all monitor scenes.

use super::{Gesture, MoldKey, impulse};
use crate::{Cursor, CursorPath};

/// Tracks capture and velocity across frames on a physical desktop.
#[derive(Default)]
pub struct Pointer {
    cursor: Cursor,
    velocity: [f32; 2],
    gesture: Gesture,
}

/// One pointer sample shared across the monitors, in desktop pixels.
pub struct PointerFrame {
    path: Option<CursorPath>,
    point: Option<[i32; 2]>,
    was_rolling: bool,
    dt: f32,
}

impl Pointer {
    /// Samples physical desktop pixels once per frame, with elapsed time in seconds.
    /// Returns the sample and an optional release velocity in pixels per second.
    pub fn begin(
        &mut self,
        key: MoldKey,
        position: Option<[i32; 2]>,
        dt: f32,
    ) -> (PointerFrame, Option<[f32; 2]>) {
        let path = self.cursor.sample(position, dt);
        let was_rolling = matches!(self.gesture, Gesture::Rolling(_));
        let release = (was_rolling && key == MoldKey::Released && position.is_some() && dt <= 0.1)
            .then(|| impulse(path, dt, self.velocity));
        let point = self.gesture.sample(key, position, dt);
        (
            PointerFrame {
                path,
                point,
                was_rolling,
                dt,
            },
            release,
        )
    }

    /// Converts the capture point to local pixels for one monitor origin.
    #[must_use]
    pub fn local(&self, sample: &PointerFrame, index: usize, origin: [i32; 2]) -> Option<[f32; 2]> {
        self.gesture.local(sample.point, index, origin)
    }
    /// Returns marker coordinates for the capturing screen only, in local pixels.
    #[must_use]
    pub fn marker(
        &self,
        sample: &PointerFrame,
        index: usize,
        origin: [i32; 2],
    ) -> Option<[f32; 2]> {
        matches!(self.gesture, Gesture::Rolling(_)).then(|| self.local(sample, index, origin))?
    }
    /// Records a layer's capture response for a monitor index.
    pub fn contact(&mut self, index: usize, active: bool) {
        self.gesture.contact(index, active);
    }

    /// Finalizes all monitor responses and returns desktop wind motion outside capture.
    pub fn finish(&mut self, sample: &PointerFrame) -> Option<CursorPath> {
        let rolling = matches!(self.gesture, Gesture::Rolling(_));
        self.velocity = if rolling && sample.was_rolling {
            impulse(sample.path, sample.dt, [0.; 2])
        } else {
            [0.; 2]
        };
        sample.path.filter(|_| !rolling && !sample.was_rolling)
    }
}

#[cfg(test)]
mod tests {
    use super::{MoldKey, Pointer};

    #[test]
    fn captured_motion_and_release_do_not_feed_the_wind() {
        let mut p = Pointer::default();
        let (idle, _) = p.begin(MoldKey::Released, Some([-22, 10]), 0.02);
        assert!(p.finish(&idle).is_none());
        let (down, _) = p.begin(MoldKey::Held, Some([-21, 10]), 0.02);
        assert_eq!(p.local(&down, 1, [-100, 0]), Some([79., 10.]));
        p.contact(1, true);
        assert_eq!(p.marker(&down, 0, [0, 0]), None);
        assert_eq!(p.marker(&down, 1, [-100, 0]), Some([79., 10.]));
        assert!(p.finish(&down).is_none());
        let (drag, _) = p.begin(MoldKey::Held, Some([-25, 12]), 0.02);
        assert!(p.finish(&drag).is_none());
        let (up, velocity) = p.begin(MoldKey::Released, Some([-25, 12]), 0.02);
        assert_eq!(velocity, Some([-200., 100.]));
        assert!(p.finish(&up).is_none());
        let (free, velocity) = p.begin(MoldKey::Released, Some([-23, 13]), 0.02);
        assert_eq!(velocity, None);
        assert!(p.finish(&free).is_some());
    }
}
