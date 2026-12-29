//! Copy normalized control values into newly built screen scenes.
use super::{Effects, Settings};
pub(super) fn configure(mut effects: Effects, settings: &Settings) -> Effects {
    if let Some(values) = settings.parameters.get(&settings.effect) {
        for (key, &value) in values {
            if let Ok(value) = i32::try_from(value) {
                effects.set_param(0, key, value);
            }
        }
    }
    effects
}

#[test]
fn desktop_uses_only_selected_screens_and_configured_controls()
-> Result<(), seasons_settings::Error> {
    let mut settings = Settings::parse("version=1\nscreens=[2]\n[parameters.snow]\ncount=149")?;
    settings.normalize();
    assert!(!super::selected(&settings, 0));
    assert!(super::selected(&settings, 1));
    let mut scene = configure(seasons_core::default_scene(800, 600), &settings);
    scene.frame(0., None);
    assert_eq!(scene.sprites().len(), 150);
    settings.enabled = false;
    assert!(!super::selected(&settings, 1));
    Ok(())
}
