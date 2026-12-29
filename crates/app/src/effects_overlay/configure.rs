//! Copy normalized control values into newly built screen scenes.
use super::{Effects, Overlay, Pointer, Screen, ScreenGroup, Settings};
fn configure(mut effects: Effects, settings: &Settings) -> Effects {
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
    assert!(!selected(&settings, 0));
    assert!(selected(&settings, 1));
    let mut scene = configure(seasons_core::default_scene(800, 600), &settings);
    scene.frame(0., None);
    assert_eq!(scene.sprites().len(), 150);
    settings.enabled = false;
    assert!(!selected(&settings, 1));
    Ok(())
}
fn selected(settings: &Settings, index: usize) -> bool {
    settings.enabled
        && (settings.screens.is_empty()
            || u32::try_from(index + 1).is_ok_and(|number| settings.screens.contains(&number)))
}

impl<'a> ScreenGroup<'a> {
    pub(super) fn new(overlays: &'a [Overlay<'a>], settings: &Settings) -> Self {
        let active: Vec<_> = overlays
            .iter()
            .enumerate()
            .filter(|(index, _)| selected(settings, *index))
            .map(|(_, overlay)| overlay)
            .collect();
        let scenes = seasons_core::desktop_scenes(active.iter().map(|overlay| overlay.size()));
        let screens = active
            .into_iter()
            .zip(scenes)
            .map(|(overlay, effects)| Screen::new(overlay, configure(effects, settings)))
            .collect();
        Self {
            screens,
            pointer: Pointer::default(),
        }
    }
}
