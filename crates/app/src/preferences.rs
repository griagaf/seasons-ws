//! Roaming configuration lifetime across display rebuilds.

use std::time::Instant;

use seasons_settings::{self as settings, Loaded, PendingSave, Settings};

use crate::log;
mod actions;

pub(crate) struct Preferences {
    pub(crate) values: Settings,
    pending: Option<PendingSave>,
    panel: Option<seasons_ui::Flyout>,
    pub(crate) rebuild: bool,
    count: u32,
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
            count: 0,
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
            count: 0,
        }
    }

    pub(crate) fn displays(&mut self, count: u32) {
        if self.count != count {
            self.panel = None;
            self.count = count;
        }
    }

    pub(crate) fn poll(&mut self, now: Instant) -> Option<(seasons_core::ParamSpec, i32)> {
        let event = self.panel_input(now);
        if let Some(timer) = &mut self.pending
            && let Err(error) = timer.poll(now, &self.values)
        {
            diagnostic(&error);
            if self.panel.is_some() {
                self.show(seasons_ui::Page::Failed);
            }
        }
        event
    }

    fn panel_input(&mut self, now: Instant) -> Option<(seasons_core::ParamSpec, i32)> {
        use seasons_ui::Command;
        if let Some(toggle) = seasons_platform::panel_request() {
            match self.panel.as_ref() {
                Some(view) if toggle => {
                    view.close();
                    self.panel = None;
                }
                Some(view) if !view.dismissed() => view.activate(),
                _ => self.show(seasons_ui::Page::Basic),
            }
            return None;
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
            self.show(page);
            return None;
        }
        if self.pending.is_none() {
            self.show(seasons_ui::Page::Failed);
            return None;
        }
        if let Command::Shortcut(value) = command {
            self.shortcut(value, now);
            return None;
        }
        self.apply(&command, now)
    }

    fn show(&mut self, page: seasons_ui::Page) {
        let animate = self.panel.take().is_none();
        self.panel = seasons_ui::Flyout::open(
            &self.values,
            seasons_platform::labels::SNOW,
            seasons_core::Snow::PARAMS,
            page,
            self.count,
            animate,
        )
        .map_err(|error| diagnostic(&error))
        .ok();
    }

    fn shortcut(&mut self, key: String, now: Instant) {
        let mut candidate = self.values.clone();
        candidate.pause_hotkey.clone_from(&key);
        candidate.normalize();
        if key != candidate.pause_hotkey {
            self.show(seasons_ui::Page::Failed);
            return;
        }
        if key != self.values.pause_hotkey {
            if let Err(error) = seasons_platform::replace_pause(&key) {
                diagnostic(&error);
                self.show(seasons_ui::Page::Failed);
                return;
            }
            self.values.pause_hotkey = key;
            if let Some(timer) = &mut self.pending {
                timer.changed(now);
            }
        }
        self.show(seasons_ui::Page::Advanced);
    }

    fn topology(&mut self, command: &seasons_ui::Command) -> bool {
        use seasons_ui::Command;
        match *command {
            Command::Effect(ref key) if key == "snow" && key != &self.values.effect => {
                self.values.effect.clone_from(key);
                self.values.normalize();
            }
            Command::All | Command::Screen(_) => {
                self.values.screens = actions::selection(&self.values.screens, self.count, command);
            }
            Command::Enabled => {
                self.values.enabled = !self.values.enabled;
            }

            _ => return false,
        }
        self.rebuild = true;
        true
    }

    fn apply(
        &mut self,
        command: &seasons_ui::Command,
        now: Instant,
    ) -> Option<(seasons_core::ParamSpec, i32)> {
        use seasons_ui::Command;

        let mut update = None;
        let reset = *command == Command::Reset;
        match *command {
            Command::Effect(_) | Command::All | Command::Screen(_) | Command::Enabled => {
                if !self.topology(command) {
                    return None;
                }
            }
            Command::Parameter(spec, value) => {
                update = Some(actions::save_tick(&mut self.values, spec, value)?);
            }
            Command::Wind => self.values.cursor_wind = !self.values.cursor_wind,
            Command::Snowballs => self.values.snowballs = !self.values.snowballs,
            Command::Fullscreen => self.values.pause_fullscreen = !self.values.pause_fullscreen,
            Command::Reset | Command::Startup => {
                match actions::system(&self.values, reset) {
                    Ok(settings) => self.values = settings,
                    Err(error) => {
                        diagnostic(&error);
                        self.show(seasons_ui::Page::Failed);
                        return None;
                    }
                }
                self.rebuild |= reset;
            }
            _ => return None,
        }
        self.pending.as_mut()?.changed(now);
        self.refresh(command);
        update
    }

    fn refresh(&mut self, command: &seasons_ui::Command) {
        use seasons_ui::Command;
        if let Command::Screen(n) = command {
            self.show(seasons_ui::Page::Displays(n - ((n - 1) % 6)));
        } else if *command == Command::All {
            self.show(seasons_ui::Page::Displays(1));
        }
        if *command == Command::Reset {
            self.show(seasons_ui::Page::Basic);
        }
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
