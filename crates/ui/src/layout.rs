//! One native lifetime and the corresponding stable command order.
use super::{Command, ParamSpec, Row, parameter};
use seasons_platform::{OverlayError, Panel, labels};
use seasons_settings::Settings;

/// Popup built from the host's current preferences and effect metadata.
pub struct Flyout {
    window: Panel,
    rows: Vec<Command>,
    top: i32,
    language: usize,
}

impl Flyout {
    /// Constructs the basic page from one installed effect.
    ///
    /// # Errors
    /// Returns the native creation or placement failure.
    pub fn open(
        values: &Settings,
        effect: labels::Pair,
        specs: &[ParamSpec],
    ) -> Result<Self, OverlayError> {
        let mut view = Self {
            window: Panel::new()?,
            rows: Vec::new(),
            top: 16,
            language: usize::from(seasons_platform::russian()),
        };
        view.add(labels::NAME, Row::Switch(values.enabled), Command::Enabled)?;
        view.add(effect, Row::Button, Command::Effect(values.effect.clone()))?;
        for &spec in specs {
            let value = spec.initial();
            view.add(
                spec.titles(),
                parameter(values, spec),
                Command::Parameter(spec, value),
            )?;
        }
        view.add(labels::EXIT, Row::Button, Command::Exit)?;
        view.window.show(view.top + 8, 1)?;
        Ok(view)
    }

    fn add(&mut self, label: labels::Pair, row: Row, command: Command) -> Result<(), OverlayError> {
        self.window.push(label[self.language], row, self.top)?;
        self.top += if matches!(row, Row::Slider(..)) {
            52
        } else {
            40
        };
        self.rows.push(command);
        Ok(())
    }

    /// True if the host should drop this flyout.
    #[must_use]
    pub fn dismissed(&self) -> bool {
        self.window.dismissed()
    }

    /// Takes the next requested action, including live drag updates.
    #[must_use]
    pub fn poll(&self) -> Option<Command> {
        if let Some(id) = self.window.click() {
            return self.rows.get(id.checked_sub(1)?).cloned();
        }
        let (id, tick) = self.window.slide()?;
        let Command::Parameter(spec, _) = *self.rows.get(id.checked_sub(1)?)? else {
            return None;
        };
        let value = from_tick(spec, tick);
        self.window.value(id, value);
        Some(Command::Parameter(spec, value))
    }
}

fn from_tick(spec: ParamSpec, tick: u16) -> i32 {
    spec.normalize(spec.limits()[0].saturating_add(i32::from(tick).saturating_mul(spec.step())))
}

#[test]
fn keyboard_ticks_round_trip_at_both_ends() -> Result<(), &'static str> {
    let spec = ParamSpec::new("x", ["X", "X"], [-10, 20], 5, 0).ok_or("grid")?;
    assert_eq!(from_tick(spec, 0), -10);
    assert_eq!(from_tick(spec, 3), 5);
    assert_eq!(from_tick(spec, u16::MAX), 20);
    Ok(())
}
