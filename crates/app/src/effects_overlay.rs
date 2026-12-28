use std::time::{Duration, Instant};

use seasons_core::{Cursor, CursorPath, Effects, Rect, Window};
use seasons_platform::{Overlay, SessionEnd, WindowBounds, WindowTracker};
use seasons_render::{RenderError, Renderer, is_device_lost};

use crate::recovery;

use seasons_core::gesture::{self, MoldKey};

const FRAME_INTERVAL: Duration = Duration::from_nanos(16_666_667);
const DEVICE_RETRY: Duration = Duration::from_millis(250);

struct Screen<'a> {
    overlay: &'a Overlay<'a>,
    effects: Effects,

    renderer: recovery::Device<Renderer<'a>>,
}

impl<'a> Screen<'a> {
    fn new(overlay: &'a Overlay<'a>) -> Self {
        let [width, height] = overlay.size();
        Self {
            overlay,

            effects: seasons_core::default_scene(width, height),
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

/// Runs the Windows message pump and draws the current display configuration.
///
/// # Errors
/// Returns the native failure when screen setup, tracking or drawing cannot continue.
pub fn run(overlays: &[Overlay<'_>]) -> Result<SessionEnd, RunError> {
    let mut group = ScreenGroup {
        screens: overlays.iter().map(Screen::new).collect(),
        pointer: Pointer::default(),
    };
    let mut tracker = WindowTracker::new(overlays)?;

    let start = Instant::now();
    let mut last_frame = start;
    let mut next_frame = last_frame;
    loop {
        if let Some(end) =
            seasons_platform::wait(next_frame.saturating_duration_since(Instant::now()))?
        {
            return Ok(end);
        }
        let now = Instant::now();
        if now < next_frame {
            continue;
        }

        if let Some(snapshot) = tracker.refresh()? {
            for screen in &mut group.screens {
                screen.sync(snapshot, now.duration_since(start));
            }
        }
        let dt = now.duration_since(last_frame).as_secs_f32();
        let input = group.sample(dt);
        let frame = group
            .screens
            .iter_mut()
            .enumerate()
            .try_for_each(|(index, screen)| {
                let mark =
                    group
                        .pointer
                        .gesture
                        .local(input.marker, index, screen.overlay.origin());
                screen.draw(dt, input.wind, mark)
            });
        last_frame = now;
        next_frame = match frame {
            Ok(()) => (next_frame + FRAME_INTERVAL).max(now),
            Err(error) if is_device_lost(&error) => Instant::now() + DEVICE_RETRY,
            Err(error) => return Err(error.into()),
        };
    }
}

#[derive(Default)]
struct Pointer {
    cursor: Cursor,
    velocity: [f32; 2],
    gesture: gesture::Gesture,
}

struct FrameInput {
    wind: Option<CursorPath>,
    marker: Option<[i32; 2]>,
}

/// Owns the screens and shared pointer history for one display configuration.
struct ScreenGroup<'a> {
    screens: Vec<Screen<'a>>,
    pointer: Pointer,
}
impl ScreenGroup<'_> {
    fn sample(&mut self, dt: f32) -> FrameInput {
        let position = seasons_platform::cursor_position();
        let path = self.pointer.cursor.sample(position, dt);
        let was_rolling = matches!(self.pointer.gesture, gesture::Gesture::Rolling(_));
        let key = match seasons_platform::mold_key() {
            seasons_platform::MoldKey::Released => MoldKey::Released,
            seasons_platform::MoldKey::Held => MoldKey::Held,
            seasons_platform::MoldKey::Cancelled => MoldKey::Cancelled,
        };
        if was_rolling && key == MoldKey::Released && position.is_some() && dt <= 0.1 {
            for screen in &mut self.screens {
                screen
                    .effects
                    .toss(gesture::impulse(path, dt, self.pointer.velocity));
            }
        }
        let point = self.pointer.gesture.sample(key, position, dt);
        for (index, screen) in self.screens.iter_mut().enumerate() {
            let local = self
                .pointer
                .gesture
                .local(point, index, screen.overlay.origin());
            let active = screen.effects.mold(local);
            self.pointer.gesture.contact(index, active);
        }
        let rolling = matches!(self.pointer.gesture, gesture::Gesture::Rolling(_));
        self.pointer.velocity = if rolling && was_rolling {
            gesture::impulse(path, dt, [0.; 2])
        } else {
            [0.; 2]
        };
        let wind = path.filter(|_| !was_rolling && !rolling);

        FrameInput {
            wind,
            marker: point.filter(|_| rolling),
        }
    }
}
