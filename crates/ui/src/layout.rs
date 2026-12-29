//! One native lifetime and the corresponding stable command order.
use super::{Command, ParamSpec, Row, parameter};
use seasons_platform::{OverlayError, Panel, labels};
use seasons_settings::Settings;

/// Expanded groups replace the parameter rows to fit a compact work area.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    /// Effect controls.
    #[default]
    Basic,
    /// Interaction and Windows preferences.
    Advanced,
    /// Require a second action before applying a reset.
    Confirm,
    /// Capture one keyboard chord.
    Recording,
    /// Recover from registration or persistence failure.
    Failed,
    /// First display number on the current page.
    Displays(u32),
}

impl Page {
    fn height(self, params: usize, count: u32) -> i32 {
        let rows = match self {
            Self::Basic => 4,
            Self::Advanced => 9,
            Self::Displays(_) => {
                4 + i32::try_from(count.min(6)).unwrap_or_default() + i32::from(count > 6)
            }
            Self::Failed => 2,
            Self::Confirm | Self::Recording => 3,
        };
        let sliders = if self == Self::Basic {
            i32::try_from(params).unwrap_or_default()
        } else {
            0
        };
        24 + 40 * rows + 52 * sliders
    }
}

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
        page: Page,
        count: u32,
    ) -> Result<Self, OverlayError> {
        let mut view = Self {
            window: Panel::new(page.height(specs.len(), count))?,
            rows: Vec::new(),
            top: 16,
            language: usize::from(seasons_platform::russian()),
        };
        view.add(labels::NAME, Row::Switch(values.enabled), Command::Enabled)?;
        match page {
            Page::Basic => view.basic(values, effect, specs)?,
            Page::Displays(first) => view.displays(values, first, count)?,
            Page::Recording => {
                view.add(labels::RECORD, Row::Button, Command::Show(Page::Advanced))?;
                view.add(labels::CLEAR, Row::Button, Command::Shortcut(String::new()))?;
                view.window.record();
            }
            Page::Failed => {
                view.add(labels::FAILURE, Row::Button, Command::Show(Page::Advanced))?;
            }
            Page::Advanced => view.advanced(values)?,
            Page::Confirm => {
                view.add(labels::CANCEL, Row::Button, Command::Show(Page::Basic))?;
                view.add(labels::CONFIRM, Row::Button, Command::Reset)?;
            }
        }
        if !matches!(page, Page::Confirm | Page::Recording | Page::Failed) {
            view.add(
                labels::RESET,
                Row::Footer(false),
                Command::Show(Page::Confirm),
            )?;
            view.add(labels::EXIT, Row::Footer(true), Command::Exit)?;
        }
        view.window
            .show(view.top + 8, if page == Page::Basic { 1 } else { 2 })?;
        Ok(view)
    }

    fn basic(
        &mut self,
        values: &Settings,
        effect: labels::Pair,
        specs: &[ParamSpec],
    ) -> Result<(), OverlayError> {
        let heading = format!(
            "{} · {}",
            labels::EFFECT[self.language],
            effect[self.language]
        );
        self.window.section(&heading, self.top)?;
        self.top += 32;
        for &spec in specs {
            let value = spec.initial();
            self.add(
                spec.titles(),
                parameter(values, spec),
                Command::Parameter(spec, value),
            )?;
        }

        self.add(labels::MORE, Row::Button, Command::Show(Page::Advanced))
    }

    fn displays(&mut self, values: &Settings, first: u32, count: u32) -> Result<(), OverlayError> {
        const PAGE_SIZE: u32 = 6;
        self.add(
            labels::BACK_ADVANCED,
            Row::Button,
            Command::Show(Page::Advanced),
        )?;
        self.add(
            labels::ALL,
            Row::Switch(values.enabled && values.screens.is_empty()),
            Command::All,
        )?;

        for number in (first..=count).take(6) {
            let label = format!("{} {number}", labels::SCREEN[self.language]);
            let checked =
                values.enabled && (values.screens.is_empty() || values.screens.contains(&number));
            self.window.push(&label, Row::Switch(checked), self.top)?;
            self.rows.push(Command::Screen(number));
            self.top += 40;
        }
        if count > PAGE_SIZE {
            let next = first.saturating_add(PAGE_SIZE);
            self.add(
                labels::NEXT,
                Row::Button,
                Command::Show(Page::Displays(if next > count { 1 } else { next })),
            )?;
        }
        Ok(())
    }

    fn advanced(&mut self, values: &Settings) -> Result<(), OverlayError> {
        self.add(labels::BACK_BASIC, Row::Button, Command::Show(Page::Basic))?;
        self.add(
            labels::DISPLAYS,
            Row::Button,
            Command::Show(Page::Displays(1)),
        )?;
        let key = if values.pause_hotkey.is_empty() {
            labels::NONE[self.language]
        } else {
            &values.pause_hotkey
        };
        let caption = format!("{}   {key}", labels::KEY[self.language]);
        self.window.push(&caption, Row::Button, self.top)?;
        self.rows.push(Command::Show(Page::Recording));
        self.top += 40;
        for (caption, value, action) in [
            (labels::WIND, values.cursor_wind, Command::Wind),
            (labels::BALLS, values.snowballs, Command::Snowballs),
            (
                labels::FULLSCREEN,
                values.pause_fullscreen,
                Command::Fullscreen,
            ),
            (labels::START, values.autostart, Command::Startup),
        ] {
            self.add(caption, Row::Switch(value), action)?;
        }
        Ok(())
    }
    fn add(&mut self, label: labels::Pair, row: Row, command: Command) -> Result<(), OverlayError> {
        self.window.push(label[self.language], row, self.top)?;
        self.top += match row {
            Row::Slider(..) => 52,
            Row::Footer(false) => 0,
            _ => 40,
        };
        self.rows.push(command);
        Ok(())
    }

    /// Updates linked switches without replacing the focused control.
    pub fn sync_displays(&self, values: &Settings) {
        for (index, row) in self.rows.iter().enumerate() {
            let checked = match row {
                Command::Enabled => values.enabled,
                Command::All => values.enabled && values.screens.is_empty(),
                Command::Screen(n) => {
                    values.enabled && (values.screens.is_empty() || values.screens.contains(n))
                }
                _ => continue,
            };
            self.window.set_checked(index + 1, checked);
        }
    }

    /// Gives focus back to the current page on a subsequent launch.
    pub fn activate(&self) {
        self.window.activate(self.window.focus().unwrap_or(1));
    }

    /// Marks an icon toggle as an explicit dismissal.
    pub fn close(&self) {
        self.window.close();
    }

    /// True if the host should drop this flyout.
    #[must_use]
    pub fn dismissed(&self) -> bool {
        self.window.dismissed()
    }

    /// Takes the next requested action, including live drag updates.
    #[must_use]
    pub fn poll(&self) -> Option<Command> {
        if let Some(key) = self.window.shortcut() {
            return Some(Command::Shortcut(key));
        }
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
