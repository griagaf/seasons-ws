//! Roaming configuration lifetime across display rebuilds.

use std::time::Instant;

use seasons_settings::{self as settings, Loaded, PendingSave, Settings};

use crate::log;

pub(crate) struct Preferences {
    pub(crate) values: Settings,
    pending: Option<PendingSave>,
    panel: Option<seasons_ui::Flyout>,
    pub(crate) rebuild: bool,
    pub(crate) count: u32,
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
        use seasons_ui::Command;
        if let Some(toggle) = seasons_platform::panel_request() {
            if self.panel.take().is_none() || !toggle {
                self.show(seasons_ui::Page::Basic);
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
        self.panel = None;
        self.panel = seasons_ui::Flyout::open(
            &self.values,
            seasons_platform::labels::SNOW,
            seasons_core::Snow::PARAMS,
            page,
            self.count,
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

    fn apply(
        &mut self,
        command: &seasons_ui::Command,
        now: Instant,
    ) -> Option<(seasons_core::ParamSpec, i32)> {
        use seasons_ui::Command;
        let timer = self.pending.as_mut()?;
        let mut update = None;
        let reset = *command == Command::Reset;
        match *command {
            Command::Effect(ref key) if key == "snow" && key != &self.values.effect => {
                self.values.effect.clone_from(key);
                self.values.normalize();
                self.rebuild = true;
            }
            Command::All | Command::Screen(_) => {
                self.values.screens = selection(&self.values.screens, self.count, command);
                self.rebuild = true;
            }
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
            Command::Reset => {
                let mut defaults = Settings::default();
                defaults.normalize();
                if self.values.autostart
                    && let Err(error) = seasons_platform::set_autostart(false)
                {
                    diagnostic(&error);
                    self.show(seasons_ui::Page::Failed);
                    return None;
                }
                if !self.values.pause_hotkey.is_empty()
                    && let Err(error) = seasons_platform::replace_pause("")
                {
                    diagnostic(&error);
                    self.show(seasons_ui::Page::Failed);
                    return None;
                }
                defaults.emergency_exit = self.values.emergency_exit;
                self.values = defaults;
                self.rebuild = true;
            }
            Command::Startup => {
                let enabled = !self.values.autostart;
                if let Err(error) = seasons_platform::set_autostart(enabled) {
                    diagnostic(&error);
                    self.show(seasons_ui::Page::Failed);
                    return None;
                }
                self.values.autostart = enabled;
            }
            _ => return None,
        }
        timer.changed(now);
        if let Command::Screen(n) = command {
            self.show(seasons_ui::Page::Displays(n - ((n - 1) % 6)));
        } else if *command == Command::All {
            self.show(seasons_ui::Page::Displays(1));
        }
        if reset {
            self.show(seasons_ui::Page::Basic);
        }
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

fn selection(old: &[u32], count: u32, cmd: &seasons_ui::Command) -> Vec<u32> {
    let seasons_ui::Command::Screen(n) = cmd else {
        return Vec::new();
    };
    let mut list: Vec<_> = (1..=count)
        .filter(|i| (old.is_empty() || old.contains(i)) != (i == n))
        .collect();
    if list.len() == usize::try_from(count).unwrap_or_default() {
        list.clear();
    }
    list
}

#[test]
fn displays_can_return_to_all() {
    use seasons_ui::Command;
    assert_eq!(selection(&[], 2, &Command::Screen(2)), [1]);
    assert_eq!(selection(&[1], 2, &Command::Screen(2)), Vec::<u32>::new());
    assert_eq!(selection(&[2], 2, &Command::All), Vec::<u32>::new());
}
