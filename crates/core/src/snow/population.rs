//! Apportion a desktop flake budget without dropping the rounding remainder.

/// Interval occupied by one monitor in the cumulative physical pixel count.
pub(super) struct Share {
    start: u128,
    end: u128,
    total: u128,
}

impl Default for Share {
    fn default() -> Self {
        Self::new(0, 1, 1)
    }
}

impl Share {
    pub(super) fn new(start: u128, area: u128, total: u128) -> Self {
        Self {
            start,
            end: start + area,
            total,
        }
    }

    /// Adjacent intervals share a rounded boundary, so their counts sum to the budget.
    pub(super) fn count(&self, budget: usize) -> usize {
        let boundary = |x: u128| (x * budget as u128 + self.total / 2) / self.total;
        // The interval is inside the desktop, so its share never exceeds the budget.
        #[allow(clippy::cast_possible_truncation)]
        let result = (boundary(self.end) - boundary(self.start)) as usize;
        result
    }
}

#[test]
fn three_equal_monitors_keep_the_last_flake() {
    assert_eq!(
        [0, 1, 2].map(|i| Share::new(i, 1, 3).count(1000)),
        [333, 334, 333]
    );
    assert_eq!(Share::new(0, 1, 5).count(4000), 800);
    assert_eq!(Share::new(1, 4, 5).count(4000), 3200);
}
