use std::time::{Duration, Instant};

use seasons_core::{CursorPath, Effects, Rect, Window};
use seasons_platform::{Overlay, SessionEnd, WindowBounds, WindowTracker};
use seasons_render::{RenderError, Renderer, is_device_lost};

use crate::recovery;
use seasons_settings::Settings;

use seasons_core::gesture::{self, MoldKey, Pointer, PointerFrame};

const FRAME_INTERVAL: Duration = Duration::from_nanos(16_666_667);
const DEVICE_RETRY: Duration = Duration::from_millis(250);

struct Screen<'a> {
    overlay: &'a Overlay<'a>,
    effects: Effects,

    renderer: recovery::Device<Renderer<'a>>,
}

impl<'a> Screen<'a> {
    fn new(overlay: &'a Overlay<'a>, effects: Effects) -> Self {
        Self {
            overlay,

            effects,
            renderer: recovery::Device::empty(),
        }
    }

    fn sync(&mut self, snapshot: &[WindowBounds], time: Duration) {
        let windows = self.overlay.local_windows(snapshot).map(|window| {
            let [left, top, right, bottom] = window.rect();
            Window::new(
                window.id(),
                Rect::new(left, top, right, bottom),
                window.corner(),
            )
        });
        self.effects.sync_at(windows, time);
    }

    fn draw(
        &mut self,
        dt: f32,
        path: Option<CursorPath>,
        point: Option<[f32; 2]>,
    ) -> Result<(), RenderError> {
        let local = path.map(|p| p.relative_to(self.overlay.origin()));
        self.effects.frame(dt, local);
        if let Some(position) = point {
            self.effects.overlay(gesture::marker(position));
        }
        self.renderer.draw(
            || {
                Renderer::new(
                    self.overlay,
                    self.effects.frame_capacity(),
                    self.effects.textures(),
                )
            },
            |renderer| renderer.draw(self.effects.sprites()),
        )
    }
}

/// Startup, snapshot or presentation failure that ends an overlay session.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RunError {
    /// Failed to initialize or query a desktop service.
    #[error(transparent)]
    Platform(#[from] seasons_platform::OverlayError),
    /// Failed to initialize graphics or present a frame.
    #[error(transparent)]
    Render(#[from] RenderError),
}

fn idle(preferences: &mut crate::preferences::Preferences) -> Result<SessionEnd, RunError> {
    const IDLE_INTERVAL: Duration = Duration::from_millis(500);
    loop {
        preferences.poll(Instant::now());
        if preferences.rebuild {
            return Ok(SessionEnd::DisplaysChanged);
        }
        if let Some(end) = seasons_platform::wait(IDLE_INTERVAL)? {
            return Ok(end);
        }
    }
}

/// Runs the Windows message pump and draws the current display configuration.
///
/// # Errors
/// Returns the native failure when screen setup, tracking or drawing cannot continue.
pub fn run(
    overlays: &[Overlay<'_>],
    preferences: &mut crate::preferences::Preferences,
) -> Result<SessionEnd, RunError> {
    preferences.count = u32::try_from(overlays.len()).unwrap_or_default();
    preferences.rebuild = false;
    let mut group = ScreenGroup::new(overlays, &preferences.values);
    if group.screens.is_empty() {
        return idle(preferences);
    }
    let mut tracker = WindowTracker::new(overlays)?;

    let mut last_frame = Instant::now();
    let mut next_frame = last_frame;
    let mut elapsed = Duration::ZERO;
    loop {
        if let Some(end) =
            seasons_platform::wait(next_frame.saturating_duration_since(Instant::now()))?
        {
            return Ok(end);
        }
        let now = Instant::now();
        if let Some((spec, value)) = preferences.poll(now) {
            for screen in &mut group.screens {
                screen.effects.set_param(0, spec.key(), value);
            }
        }
        if preferences.rebuild {
            return Ok(SessionEnd::DisplaysChanged);
        }
        if seasons_platform::paused(preferences.values.pause_fullscreen) {
            group.suspend();
            if let Some(end) = idle_until_resume(preferences)? {
                return Ok(end);
            }
            for screen in &group.screens {
                screen.overlay.set_visible(true);
            }
            last_frame = Instant::now();
            next_frame = last_frame;
            continue;
        }
        if now < next_frame {
            continue;
        }

        let step = now.duration_since(last_frame).min(FRAME_INTERVAL * 6);
        elapsed += step;
        if let Some(snapshot) = tracker.refresh()? {
            for screen in &mut group.screens {
                screen.sync(snapshot, elapsed);
            }
        }
        let dt = step.as_secs_f32();
        let frame = group.present(dt, &preferences.values);
        last_frame = now;
        next_frame = match frame {
            Ok(()) => (next_frame + FRAME_INTERVAL).max(now),
            Err(error) if is_device_lost(&error) => Instant::now() + DEVICE_RETRY,
            Err(error) => return Err(error.into()),
        };
    }
}

fn idle_until_resume(
    preferences: &mut crate::preferences::Preferences,
) -> Result<Option<SessionEnd>, RunError> {
    while seasons_platform::paused(preferences.values.pause_fullscreen) {
        preferences.poll(Instant::now());
        if preferences.rebuild {
            return Ok(Some(SessionEnd::DisplaysChanged));
        }
        if let Some(end) = seasons_platform::wait(DEVICE_RETRY)? {
            return Ok(Some(end));
        }
    }
    Ok(None)
}

fn mold_key() -> MoldKey {
    match seasons_platform::mold_key() {
        seasons_platform::MoldKey::Released => MoldKey::Released,
        seasons_platform::MoldKey::Held => MoldKey::Held,
        seasons_platform::MoldKey::Cancelled => MoldKey::Cancelled,
    }
}

struct FrameInput {
    wind: Option<CursorPath>,
    marker: PointerFrame,
}

/// Owns the screens and shared pointer history for one display configuration.
struct ScreenGroup<'a> {
    screens: Vec<Screen<'a>>,
    pointer: Pointer,
}
fn selected(settings: &Settings, index: usize) -> bool {
    settings.enabled
        && (settings.screens.is_empty()
            || u32::try_from(index + 1).is_ok_and(|number| settings.screens.contains(&number)))
}

impl<'a> ScreenGroup<'a> {
    fn new(overlays: &'a [Overlay<'a>], settings: &Settings) -> Self {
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

impl ScreenGroup<'_> {
    fn suspend(&mut self) {
        self.pointer = Pointer::default();
        for screen in &mut self.screens {
            screen.effects.mold(None);
            screen.overlay.set_visible(false);
        }
    }

    fn present(&mut self, dt: f32, settings: &Settings) -> Result<(), RenderError> {
        let input = self.sample(dt, settings);
        self.screens
            .iter_mut()
            .enumerate()
            .try_for_each(|(index, screen)| {
                let mark = self
                    .pointer
                    .marker(&input.marker, index, screen.overlay.origin());
                screen.draw(dt, input.wind, mark)
            })
    }

    fn sample(&mut self, dt: f32, settings: &Settings) -> FrameInput {
        let position = (settings.cursor_wind || settings.snowballs)
            .then(seasons_platform::cursor_position)
            .flatten();
        let key = if settings.snowballs {
            mold_key()
        } else {
            MoldKey::Released
        };
        let (marker, release) = self.pointer.begin(key, position, dt);
        if settings.snowballs {
            self.interact(&marker, release);
        }
        let wind = self
            .pointer
            .finish(&marker)
            .filter(|_| settings.cursor_wind);
        FrameInput { wind, marker }
    }

    fn interact(&mut self, marker: &PointerFrame, release: Option<[f32; 2]>) {
        for (index, screen) in self.screens.iter_mut().enumerate() {
            if let Some(velocity) = release {
                screen.effects.toss(velocity);
            }
            let local = self.pointer.local(marker, index, screen.overlay.origin());
            self.pointer.contact(index, screen.effects.mold(local));
        }
    }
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
