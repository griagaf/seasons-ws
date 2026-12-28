//! Effect metadata shared by configuration validation and controls.

/// Stable identifier, localized labels and a bounded integer grid for one setting.
///
/// # Examples
/// ```
/// use seasons_core::ParamSpec;
/// let speed=ParamSpec::new("speed",["Speed","Скорость"],[0,300],5,100)
///     .ok_or("invalid grid")?;
/// assert_eq!(speed.normalize(104),105);
/// assert_eq!(speed.normalize(-50),0);
/// # Ok::<(), &'static str>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParamSpec {
    key: &'static str,
    title: [&'static str; 2],
    limits: [i32; 2],
    step: i32,
    initial: i32,
}

impl ParamSpec {
    /// Returns None for an empty identifier or label, unordered limits or a nonpositive step.
    /// Both endpoints and the default must be on the grid starting at the minimum.
    #[must_use]
    pub const fn new(
        key: &'static str,
        title: [&'static str; 2],
        limits: [i32; 2],
        step: i32,
        initial: i32,
    ) -> Option<Self> {
        let [lo, hi] = limits;
        if key.is_empty()
            || title[0].is_empty()
            || title[1].is_empty()
            || step <= 0
            || lo > initial
            || initial > hi
            || lo == hi
            || !hi.abs_diff(lo).is_multiple_of(step.cast_unsigned())
            || !initial.abs_diff(lo).is_multiple_of(step.cast_unsigned())
        {
            return None;
        }
        Some(Self {
            key,
            title,
            limits,
            step,
            initial,
        })
    }
    /// Machine-readable key scoped to the layer, independent of language.
    #[must_use]
    pub const fn key(self) -> &'static str {
        self.key
    }
    /// English and Russian display labels, including units when relevant.
    #[must_use]
    pub const fn titles(self) -> [&'static str; 2] {
        self.title
    }
    /// Inclusive range in display units.
    #[must_use]
    pub const fn limits(self) -> [i32; 2] {
        self.limits
    }
    /// Distance between adjacent valid positions.
    #[must_use]
    pub const fn step(self) -> i32 {
        self.step
    }
    /// Initial setting used when this key is absent.
    #[must_use]
    pub const fn initial(self) -> i32 {
        self.initial
    }
    /// Clamps and snaps to the closest grid point. A tie selects the greater value.
    #[must_use]
    pub fn normalize(self, value: i32) -> i32 {
        let [lo, hi] = self.limits;
        let offset = i64::from(value.clamp(lo, hi)) - i64::from(lo);
        let step = i64::from(self.step);
        i32::try_from(i64::from(lo) + ((offset + step / 2) / step) * step).unwrap_or(self.initial)
    }
}
