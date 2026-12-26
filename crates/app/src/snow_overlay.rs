use std::{
    error::Error,
    time::{Duration, Instant},
};

use seasons_core::{Rect, Snow, Sprite, Window, WindowDrifts};
use seasons_platform::{Overlay, SessionEnd, WindowBounds, WindowTracker};
use seasons_render::{RenderError, Renderer, is_device_lost};

use crate::recovery;

const FRAME_INTERVAL: Duration = Duration::from_nanos(16_666_667);
const DEVICE_RETRY: Duration = Duration::from_millis(250);

struct Screen<'a> {
    overlay: &'a Overlay<'a>,
    snow: Snow,
    windows: Vec<Window>,
    drifts: WindowDrifts,
    sprites: Vec<Sprite>,
    renderer: Option<Renderer<'a>>,
}

impl<'a> Screen<'a> {
    fn new(overlay: &'a Overlay<'a>) -> Self {
        let [width, height] = overlay.size();
        let snow = Snow::new(width, height);
        Self {
            overlay,
            sprites: Vec::with_capacity(snow.sprite_count()),
            snow,
            drifts: WindowDrifts::new(width, height),
            windows: Vec::new(),
            renderer: None,
        }
    }

    fn sync(&mut self, snapshot: &[WindowBounds]) {
        self.windows.clear();
        self.windows
            .extend(self.overlay.local_windows(snapshot).map(|window| Window {
                id: window.id,
                corner: window.corner,
                bounds: Rect {
                    left: window.left,
                    top: window.top,
                    right: window.right,
                    bottom: window.bottom,
                },
            }));
        self.drifts.sync(&self.windows);
    }

    fn draw(&mut self, dt: f32) -> Result<(), RenderError> {
        self.snow.update_with_windows(dt, &mut self.drifts);
        self.sprites.clear();
        self.drifts.emit(&mut self.sprites);
        self.snow.emit(&mut self.sprites);
        recovery::draw(
            &mut self.renderer,
            || Renderer::new(self.overlay, self.sprites.len()),
            |renderer| renderer.draw(&self.sprites),
        )
    }
}

pub fn run(overlays: &[Overlay<'_>]) -> Result<SessionEnd, Box<dyn Error>> {
    let mut screens: Vec<_> = overlays.iter().map(Screen::new).collect();
    let mut tracker = WindowTracker::new(overlays)?;
    let mut last_frame = Instant::now();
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
            for screen in &mut screens {
                screen.sync(snapshot);
            }
        }
        let dt = now.duration_since(last_frame).as_secs_f32();
        let frame = screens.iter_mut().try_for_each(|screen| screen.draw(dt));
        last_frame = now;
        next_frame = match frame {
            Ok(()) => (next_frame + FRAME_INTERVAL).max(now),
            Err(error) if is_device_lost(&error) => Instant::now() + DEVICE_RETRY,
            Err(error) => return Err(error.into()),
        };
    }
}
