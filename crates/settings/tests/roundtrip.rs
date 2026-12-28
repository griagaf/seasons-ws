//! End-to-end startup and edit persistence in a private roaming folder.

use seasons_settings::{Error, Loaded, PendingSave, Settings, load};
use std::{
    fs,
    time::{Duration, Instant},
};

#[test]
fn desktop_options_survive_a_cold_start_and_an_invalid_shortcut() -> Result<(), Error> {
    let dir = std::env::temp_dir().join(format!("seasons-roundtrip-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let path = dir.join("settings.toml");
    let source = r#"
        version=1
        enabled=false
        effect="snow"
        cursor_wind=false
        snowballs=false
        screens=[3,1]
        pause_fullscreen=false
        autostart=true
        pause_hotkey="Alt+F9"
        emergency_exit=false

        [parameters.snow]
        count=250
        size=75
        speed=120
        opacity=43
        wind=0
    "#;
    let original = Settings::parse(source)?;
    let mut timer = PendingSave::new(path.clone());
    let now = Instant::now();
    timer.changed(now);
    timer.poll(now + Duration::from_secs(1), &original)?;
    let Loaded::Ready(mut loaded) = load(&path)? else {
        panic!("saved settings required")
    };
    assert_eq!(loaded, original);
    assert!(loaded.autostart && !loaded.enabled && !loaded.pause_fullscreen);
    assert!(!loaded.emergency_exit && !loaded.snowballs && !loaded.cursor_wind);
    assert_eq!(loaded.pause_hotkey, "Alt+F9");
    assert_eq!(loaded.screens, [1, 3]);
    loaded.pause_hotkey = "Ctrl+Ctrl+W".into();
    timer.changed(now);
    timer.flush(&loaded)?;
    let Loaded::Ready(saved) = load(&path)? else {
        panic!("valid preferences")
    };
    assert!(saved.pause_hotkey.is_empty());
    assert_eq!(saved.parameters, original.parameters);
    fs::remove_file(path)?;
    fs::remove_dir(dir)?;
    Ok(())
}

#[test]
fn oversized_input_is_preserved() -> Result<(), Error> {
    let path = std::env::temp_dir().join(format!("seasons-limit-{}.toml", std::process::id()));
    let file = fs::File::create_new(&path)?;
    let bytes = 256 * 1024 + 1;
    file.set_len(bytes)?;
    drop(file);
    assert!(matches!(load(&path), Err(Error::TooLarge)));
    assert_eq!(fs::metadata(&path)?.len(), bytes);
    fs::remove_file(path)?;
    Ok(())
}
