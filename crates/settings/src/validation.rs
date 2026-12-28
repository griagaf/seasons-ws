//! Canonical preferences shared by file loading and panel edits.

use super::Settings;

/// Extension metadata may have a different type from today's integer controls.
pub(super) fn filter_extensions(table: &mut toml::Table) {
    if let Some(screens) = table.get_mut("screens").and_then(toml::Value::as_array_mut) {
        screens.retain(|number| number.as_integer().is_none_or(|n| u32::try_from(n).is_ok()));
    }
    let Some(groups) = table
        .get_mut("parameters")
        .and_then(toml::Value::as_table_mut)
    else {
        return;
    };
    groups.retain(|name, group| {
        let Some(values) = group.as_table_mut() else {
            return name == "snow";
        };
        values.retain(|key, value| {
            value.is_integer()
                || (name == "snow"
                    && seasons_core::Snow::PARAMS
                        .iter()
                        .any(|spec| spec.key() == key))
        });
        true
    });
}

impl Settings {
    /// Selects the available layer and snaps its controls to their declared grids.
    /// Keeps unavailable screens and extension values for later sessions.
    pub fn normalize(&mut self) {
        if self.effect != "snow" {
            self.effect = "snow".into();
        }
        self.screens.retain(|number| *number != 0);
        self.screens.sort_unstable();
        self.screens.dedup();
        if !valid_shortcut(&self.pause_hotkey) {
            self.pause_hotkey.clear();
        }
        let params = self.parameters.entry(self.effect.clone()).or_default();
        for spec in seasons_core::Snow::PARAMS {
            let value = params
                .entry(spec.key().into())
                .or_insert(i64::from(spec.initial()));
            let [min, max] = spec.limits();
            let bounded = (*value).clamp(i64::from(min), i64::from(max));
            *value = i64::from(spec.normalize(i32::try_from(bounded).unwrap_or(spec.initial())));
        }
    }
}

fn valid_shortcut(shortcut: &str) -> bool {
    let mut parts = shortcut.rsplit('+');
    let Some(key) = parts.next() else {
        return false;
    };
    let valid_key = matches!(key.as_bytes(), [b'A'..=b'Z' | b'0'..=b'9'])
        || key
            .strip_prefix('F')
            .is_some_and(|n| !n.starts_with('0') && matches!(n.parse::<u8>(), Ok(1..=24)));
    let mut modifiers = Vec::new();
    for part in parts {
        if !matches!(part, "Ctrl" | "Alt" | "Shift" | "Win") || modifiers.contains(&part) {
            return false;
        }
        modifiers.push(part);
    }
    valid_key
        && !modifiers.is_empty()
        && !(key == "F10"
            && ["Ctrl", "Alt", "Shift"]
                .iter()
                .all(|m| modifiers.contains(m)))
}

#[test]
fn normalizes_once_and_keeps_unknown_controls() -> Result<(), super::Error> {
    let settings = Settings::parse(
        r#"
        version=1
        effect="missing"
        screens=[2,0,2,1,-1,4294967296]
        pause_hotkey="Ctrl+F9"
        [parameters.snow]
        speed=108
        count=9223372036854775807
        size=-10
        new_key=3
        unknown_text="future"
        [parameters.other]
        mode=true
    "#,
    )?;
    assert!(matches!(
        Settings::parse("version=1\n[parameters.snow]\nwind=true"),
        Err(super::Error::Invalid)
    ));
    let snow = &settings.parameters["snow"];
    assert_eq!(
        (snow["count"], snow["speed"], snow["size"]),
        (4000, 110, 25)
    );
    assert_eq!(
        (snow["wind"], snow["opacity"], snow["new_key"]),
        (100, 100, 3)
    );
    assert_eq!(settings.screens, [1, 2]);
    assert_eq!(settings.pause_hotkey, "Ctrl+F9");
    for key in ["Ctrl+Ctrl+A", "Alt+F25", "Shift+Alt+Ctrl+F10", "A"] {
        assert!(!valid_shortcut(key));
    }
    let saved = Settings::parse(&settings.encode()?)?;
    assert_eq!(settings, saved);
    Ok(())
}
