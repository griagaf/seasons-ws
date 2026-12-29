//! Roaming configuration lifetime across display rebuilds.

use std::time::Instant;

use seasons_settings::{self as settings, Loaded, PendingSave, Settings};

use crate::log;

pub(crate) struct Preferences {
    pub(crate) values: Settings,
    pending: Option<PendingSave>,
    panel: Option<seasons_ui::Flyout>,
    pub(crate) rebuild: bool,
}

impl Preferences {
    pub(crate) fn open() -> Self {
        let mut defaults = Settings::default();
        defaults.normalize();
        let fallback = Self {
            values: defaults,
            pending: None,
            panel: None,
            rebuild: false,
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
            rebuild: false,
        }
    }

    pub(crate) fn poll(&mut self, now: Instant) -> Option<(seasons_core::ParamSpec, i32)> {
        let event = self.panel_input(now);
        if let Some(timer) = &mut self.pending
            && let Err(error) = timer.poll(now, &self.values)
        {
            diagnostic(&error);
        }
        event
    }

    fn panel_input(&mut self, now: Instant) -> Option<(seasons_core::ParamSpec, i32)> {
        use seasons_ui::{Command, Flyout};
        if let Some(toggle) = seasons_platform::panel_request()
            && (self.panel.take().is_none() || !toggle)
        {
            match Flyout::open(
                &self.values,
                seasons_platform::labels::SNOW,
                seasons_core::Snow::PARAMS,
                seasons_ui::Page::Basic,
            ) {
                Ok(view) => self.panel = Some(view),
                Err(error) => diagnostic(&error),
            }
        }
        let view = self.panel.as_ref()?;
        if view.dismissed() {
            self.panel = None;
            return None;
        }
        let command = view.poll()?;
        if command == Command::Exit {
            seasons_platform::quit();
            return None;
        }
        if let Command::Show(page) = command {
            self.panel = None;
            self.panel = Flyout::open(
                &self.values,
                seasons_platform::labels::SNOW,
                seasons_core::Snow::PARAMS,
                page,
            )
            .map_err(|error| diagnostic(&error))
            .ok();
            return None;
        }
        let timer = self.pending.as_mut()?;
        let mut update = None;
        match command {
            Command::Enabled => {
                self.values.enabled = !self.values.enabled;
                self.rebuild = true;
            }
            Command::Parameter(spec, value) => {
                let group = self.values.parameters.get_mut(&self.values.effect)?;
                let saved = group.get_mut(spec.key())?;
                if *saved == i64::from(value) {
                    return None;
                }
                *saved = i64::from(value);
                update = Some((spec, value));
            }
            Command::Wind => self.values.cursor_wind = !self.values.cursor_wind,
            Command::Snowballs => self.values.snowballs = !self.values.snowballs,
            Command::Fullscreen => self.values.pause_fullscreen = !self.values.pause_fullscreen,
            Command::Startup => {
                let enabled = !self.values.autostart;
                if let Err(error) = seasons_platform::set_autostart(enabled) {
                    diagnostic(&error);
                    return None;
                }
                self.values.autostart = enabled;
            }
            _ => return None,
        }
        timer.changed(now);
        update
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
