//! Fallible system changes before publishing the settings snapshot.
use super::Settings;

pub(super) fn system(old: &Settings, reset: bool) -> std::io::Result<Settings> {
    if !reset {
        let mut settings = old.clone();
        settings.autostart = !old.autostart;
        seasons_platform::set_autostart(settings.autostart)?;
        return Ok(settings);
    }
    let mut defaults = Settings {
        emergency_exit: old.emergency_exit,
        ..Settings::default()
    };
    defaults.normalize();
    if old.autostart {
        seasons_platform::set_autostart(false)?;
    }
    if !old.pause_hotkey.is_empty()
        && let Err(error) = seasons_platform::replace_pause("")
    {
        if old.autostart
            && let Err(restore) = seasons_platform::set_autostart(true)
        {
            super::diagnostic(&restore);
        }
        return Err(std::io::Error::other(error));
    }
    Ok(defaults)
}
