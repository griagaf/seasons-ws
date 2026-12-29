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

pub(super) fn select_displays(values: &mut Settings, count: u32, cmd: &seasons_ui::Command) {
    let seasons_ui::Command::Screen(number) = cmd else {
        values.enabled = !values.enabled || !values.screens.is_empty();
        values.screens.clear();
        return;
    };
    let selected: Vec<_> = (1..=count)
        .filter(|i| {
            let on = values.enabled && (values.screens.is_empty() || values.screens.contains(i));
            on != (i == number)
        })
        .collect();
    values.enabled = !selected.is_empty();
    values.screens = selected;
    if values.screens.len() == usize::try_from(count).unwrap_or_default() {
        values.screens.clear();
    }
}

#[test]
fn displays_can_toggle_through_none_one_and_all() {
    use seasons_ui::Command::{All, Screen};
    let mut values = Settings::default();
    for (command, enabled, screens) in [
        (Screen(2), true, vec![1]),
        (Screen(1), false, vec![]),
        (Screen(2), true, vec![2]),
        (All, true, vec![]),
        (All, false, vec![]),
        (All, true, vec![]),
    ] {
        select_displays(&mut values, 2, &command);
        assert_eq!((values.enabled, &values.screens), (enabled, &screens));
    }
}

pub(super) fn parameter(saved: i64, spec: seasons_core::ParamSpec, value: i32) -> Option<i32> {
    let value = spec.normalize(value);
    if saved == i64::from(value) {
        return None;
    }
    Some(value)
}

#[test]
fn unchanged_ticks_do_not_schedule_writes() {
    for &spec in seasons_core::Snow::PARAMS {
        let [min, max] = spec.limits();
        assert_eq!(parameter(i64::from(min), spec, i32::MIN), None);
        assert_eq!(parameter(i64::from(min), spec, i32::MAX), Some(max));
    }
}

pub(super) fn save_tick(
    values: &mut Settings,
    spec: seasons_core::ParamSpec,
    value: i32,
) -> Option<(seasons_core::ParamSpec, i32)> {
    let group = values.parameters.get_mut(&values.effect)?;
    let saved = group.get_mut(spec.key())?;
    let value = parameter(*saved, spec, value)?;
    *saved = i64::from(value);
    Some((spec, value))
}

#[test]
fn live_controls_use_the_persisted_grid() -> Result<(), seasons_settings::Error> {
    let mut values = Settings::default();
    values.normalize();
    for &spec in seasons_core::Snow::PARAMS {
        let max = spec.limits()[1];
        let start = spec.limits()[0];
        let changed = if spec.initial() == max { start } else { max };
        assert_eq!(save_tick(&mut values, spec, changed), Some((spec, changed)));
        assert_eq!(save_tick(&mut values, spec, changed), None);
    }
    assert_eq!(Settings::parse(&values.encode()?)?, values);
    Ok(())
}
