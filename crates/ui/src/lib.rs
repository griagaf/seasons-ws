#![warn(missing_docs)]
#![forbid(unsafe_code)]

//! Settings presentation between the app and native platform controls.
//!
//! ```
//! let command = seasons_ui::Command::Reset;
//! assert_eq!(command, seasons_ui::Command::Reset);
//! ```
mod layout;
pub use layout::{Flyout, Page};
use seasons_core::ParamSpec;
use seasons_platform::Row;

/// User intent, applied by the host after native dispatch returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Navigate without changing settings.
    Show(Page),
    /// Toggle animation.
    Enabled,
    /// Select a registered effect by key.
    Effect(String),
    /// Change one effect parameter in display units.
    Parameter(ParamSpec, i32),
    /// Toggle cursor interaction.
    Wind,
    /// Toggle molding and throwing.
    Snowballs,
    /// Select all displays.
    All,
    /// Toggle a one-based display number.
    Screen(u32),
    /// Toggle automatic full-screen pause.
    Fullscreen,
    /// Toggle startup at sign-in.
    Startup,
    /// Register a validated shortcut or clear it.
    Shortcut(String),
    /// Restore defaults after explicit confirmation.
    Reset,
    /// Quit from the footer.
    Exit,
}

/// Projects an effect descriptor and current value onto a native slider grid.
#[must_use]
pub fn slider(spec: ParamSpec, current: i32) -> Row {
    let [low, high] = spec.limits();
    let value = spec.normalize(current);
    let ticks =
        |n: i32| u16::try_from(n.abs_diff(low) / spec.step().cast_unsigned()).unwrap_or(u16::MAX);
    Row::Slider(ticks(high), ticks(value), value)
}

/// Projects a saved preference or the declared default onto the effect grid.
#[must_use]
pub fn parameter(settings: &seasons_settings::Settings, spec: ParamSpec) -> Row {
    let value = settings
        .parameters
        .get(&settings.effect)
        .and_then(|values| values.get(spec.key()))
        .and_then(|&v| i32::try_from(v).ok())
        .unwrap_or(spec.initial());
    slider(spec, value)
}

#[test]
fn effect_grid_uses_declared_steps_and_minimum() -> Result<(), &'static str> {
    let spec = ParamSpec::new("x", ["X", "X"], [-10, 20], 5, 0).ok_or("grid")?;
    assert!(matches!(slider(spec, 4), Row::Slider(6, 3, 5)));
    assert!(matches!(slider(spec, 100), Row::Slider(6, 6, 20)));
    Ok(())
}
