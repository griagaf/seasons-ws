//! Monitor ownership and local coordinates for desktop pointer gestures.

use crate::{CursorPath, Region, Sprite};

/// Platform-independent state of the interaction key.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MoldKey {
    /// Released, allowing another gesture.
    Released,
    /// Pressed on a readable desktop.
    Held,
    /// Cancelled until the key is released.
    Cancelled,
}

#[derive(Default)]
/// Tracks which monitor captured the current gesture.
pub enum Gesture {
    #[default]
    /// Waits for key release after cancellation.
    Blocked,
    /// Ready to contact a layer.
    Ready,
    /// Captured by the specified monitor index.
    Rolling(usize),
}

/// Use the release frame if the cursor is still moving. One stationary frame
/// lets the Shift transition arrive just after the last pointer sample.
#[must_use]
pub fn impulse(path: Option<CursorPath>, dt: f32, previous: [f32; 2]) -> [f32; 2] {
    if !dt.is_finite() || !(0.0..=0.1).contains(&dt) || dt == 0.0 {
        return [0.; 2];
    }
    let Some(path) = path else { return previous };
    [
        (path.to()[0] - path.from()[0]) / dt,
        (path.to()[1] - path.from()[1]) / dt,
    ]
}

impl Gesture {
    /// Samples desktop pixels and elapsed seconds, rejecting gaps over 100 ms.
    pub fn sample(&mut self, key: MoldKey, point: Option<[i32; 2]>, dt: f32) -> Option<[i32; 2]> {
        match key {
            MoldKey::Released => *self = Self::Ready,
            MoldKey::Cancelled => *self = Self::Blocked,
            MoldKey::Held if point.is_none() || dt > 0.1 => *self = Self::Blocked,
            MoldKey::Held if !matches!(self, Self::Blocked) => return point,
            MoldKey::Held => {}
        }
        None
    }

    /// Returns local physical pixels only for an eligible monitor.
    #[must_use]
    // Signed physical screen coordinates fit the exact desktop range of the overlay.
    #[allow(clippy::cast_precision_loss)]
    pub fn local(
        &self,
        point: Option<[i32; 2]>,
        monitor: usize,
        origin: [i32; 2],
    ) -> Option<[f32; 2]> {
        if matches!(self, Self::Blocked)
            || matches!(self, Self::Rolling(owner) if *owner != monitor)
        {
            return None;
        }
        let [x, y] = point?;
        Some([x as f32 - origin[0] as f32, y as f32 - origin[1] as f32])
    }

    /// Records capture or loss after polling one screen.
    pub fn contact(&mut self, monitor: usize, active: bool) {
        if active {
            *self = Self::Rolling(monitor);
        } else if matches!(self, Self::Rolling(owner) if *owner == monitor) {
            *self = Self::Blocked;
        }
    }
}

/// Creates two pointer quads near a captured monitor-local point in pixels.
#[must_use]
pub fn marker([x, y]: [f32; 2]) -> [Sprite; 2] {
    let y = if y > 24.0 { y - 18.0 } else { y + 18.0 };
    [(6.0, [18, 83, 164]), (3.5, [175, 248, 255])]
        .map(|(radius, tint)| Sprite::new(Region::LIGHT, [x, y], [radius; 2]).painted(tint, 1.0))
}

mod pointer;
pub use pointer::{Pointer, PointerFrame};

#[cfg(test)]
mod tests {
    use super::{Gesture, MoldKey};

    const CURSOR: Option<[i32; 2]> = Some([-45, 50]);

    #[test]
    fn escape_pause_and_unavailable_desktop_require_shift_release() {
        for (key, point, dt) in [
            (MoldKey::Cancelled, CURSOR, 0.016),
            (MoldKey::Held, CURSOR, 0.101),
            (MoldKey::Held, None, 0.016),
        ] {
            let mut gesture = Gesture::default();
            assert_eq!(gesture.sample(MoldKey::Held, CURSOR, 0.016), None);
            gesture.sample(MoldKey::Released, CURSOR, 0.016);
            assert_eq!(gesture.sample(MoldKey::Held, CURSOR, 0.016), CURSOR);
            gesture.contact(0, true);
            assert_eq!(gesture.sample(key, point, dt), None);
            assert_eq!(gesture.sample(MoldKey::Held, CURSOR, 0.016), None);
            gesture.sample(MoldKey::Released, CURSOR, 0.016);
            assert_eq!(gesture.sample(MoldKey::Held, CURSOR, 0.016), CURSOR);
        }
    }

    #[test]
    fn only_the_owner_can_end_the_roll_and_prevent_immediate_reacquisition() {
        let mut gesture = Gesture::default();
        gesture.sample(MoldKey::Released, CURSOR, 0.016);
        let point = gesture.sample(MoldKey::Held, CURSOR, 0.016);
        gesture.contact(1, true);
        gesture.contact(0, false);
        assert_eq!(gesture.local(point, 0, [0, 0]), None);
        assert_eq!(gesture.local(point, 1, [-1920, -50]), Some([1875.0, 100.0]));
        gesture.contact(1, false);
        assert_eq!(gesture.local(point, 2, [-1920, 0]), None);
        assert_eq!(gesture.sample(MoldKey::Held, CURSOR, 0.016), None);
    }
}

#[cfg(test)]
// A rejected sample must return the exact zero vector.
#[allow(clippy::float_cmp)]
#[test]
fn release_uses_the_final_motion_and_rejects_a_pause() {
    let path = Some(CursorPath::new([0., 0.], [-20., 10.]).expect("finite path"));
    let last = impulse(path, 0.02, [0.; 2]);
    assert_eq!(last, [-1000., 500.]);
    assert_eq!(impulse(None, 0.02, last), last);
    assert_eq!(impulse(None, 0.15, last), [0.; 2]);
    assert_eq!(impulse(path, 0., last), [0.; 2]);
}
