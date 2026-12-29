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

pub(super) fn selection(old: &[u32], count: u32, cmd: &seasons_ui::Command) -> Vec<u32> {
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
