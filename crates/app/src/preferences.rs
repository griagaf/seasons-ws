//! Roaming configuration lifetime across display rebuilds.

use std::time::Instant;

use seasons_settings::{self as settings, Loaded, PendingSave, Settings};

use crate::log;

pub(crate) struct Preferences {
    pub(crate) values: Settings,
    pending: Option<PendingSave>,
    panel: Option<seasons_ui::Flyout>,
}

impl Preferences {
    pub(crate) fn open() -> Self {
        let mut defaults = Settings::default();
        defaults.normalize();
        let fallback = Self {
            values: defaults,
            pending: None,
            panel: None,
        };
        let dir = match log::directory("APPDATA") {
            Ok(dir) => dir,
            Err(error) => {
                diagnostic(&error);
                return fallback;
            }
        };
        let path = dir.join("settings.toml");
        let mut timer = PendingSave::new(path.clone());
        let values = match settings::load(&path) {
            Ok(Loaded::Ready(values)) => {
                if let Err(error) = seasons_platform::set_autostart(values.autostart) {
                    diagnostic(&error);
                }
                values
            }
            Ok(status) => {
                if let Loaded::Recovered(copy) = status {
                    diagnostic(&format!("invalid TOML, backup {}", copy.display()));
                }
                timer.changed(Instant::now());
                fallback.values
            }
            Err(error) => {
                diagnostic(&error);
                return fallback;
            }
        };
        Self {
            values,
            pending: Some(timer),
            panel: None,
        }
    }

    pub(crate) fn poll(&mut self, now: Instant) {
        self.panel_input();
        if let Some(enabled) = seasons_platform::startup_request() {
            self.startup(enabled, now);
        }
        if let Some(timer) = &mut self.pending
            && let Err(error) = timer.poll(now, &self.values)
        {
            diagnostic(&error);
        }
    }

    fn panel_input(&mut self) {
        use seasons_ui::{Command, Flyout};
        if let Some(toggle) = seasons_platform::panel_request()
            && (self.panel.take().is_none() || !toggle)
        {
            match Flyout::open(
                &self.values,
                seasons_platform::labels::SNOW,
                seasons_core::Snow::PARAMS,
            ) {
                Ok(view) => self.panel = Some(view),
                Err(error) => diagnostic(&error),
            }
        }
        let Some(view) = &self.panel else { return };
        if view.dismissed() || matches!(view.poll(), Some(Command::Exit)) {
            self.panel = None;
        }
    }

    fn startup(&mut self, enabled: bool, now: Instant) {
        let Some(timer) = &mut self.pending else {
            seasons_platform::show_error("Seasons: настройки недоступны для записи.");
            return;
        };
        if let Err(error) = seasons_platform::set_autostart(enabled) {
            seasons_platform::show_error(&error.to_string());
            return;
        }
        self.values.autostart = enabled;
        timer.changed(now);
    }

    pub(crate) fn finish(self) {
        if let Some(mut timer) = self.pending
            && let Err(error) = timer.flush(&self.values)
        {
            diagnostic(&error);
        }
    }
}

fn diagnostic(error: &impl std::fmt::Display) {
    let message = format!("settings: {error}");
    if log::record(&message).is_err() {
        eprintln!("{message}");
    }
}
