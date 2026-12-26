use std::{
    error::Error,
    time::{Duration, Instant},
};

use seasons_core::{Rect, Snow, Window, WindowDrifts};
use seasons_platform::{Overlay, WindowTracker};
use seasons_render::{Renderer, is_device_lost};

use crate::recovery;

const FRAME_INTERVAL: Duration = Duration::from_nanos(16_666_667);
const DEVICE_RETRY: Duration = Duration::from_millis(250);

pub fn run(overlay: &Overlay<'_>) -> Result<(), Box<dyn Error>> {
    let [width, height] = overlay.size();
    let mut snow = Snow::new(width, height);
    let mut tracker = WindowTracker::new(std::slice::from_ref(overlay))?;
    let mut windows = Vec::new();
    let mut drifts = WindowDrifts::new(width, height);
    let mut sprites = Vec::with_capacity(snow.sprite_count());
    let mut renderer = None;
    let mut last_frame = Instant::now();
    let mut next_frame = last_frame;
    loop {
        if !overlay.wait(next_frame.saturating_duration_since(Instant::now()))? {
            return Ok(());
        }
        let now = Instant::now();
        if now < next_frame {
            continue;
        }

        if let Some(snapshot) = tracker.refresh()? {
            windows.clear();
            windows.extend(overlay.local_windows(snapshot).map(|window| Window {
                id: window.id,
                bounds: Rect {
                    left: window.left,
                    top: window.top,
                    right: window.right,
                    bottom: window.bottom,
                },
            }));
            drifts.sync(&windows);
        }
        snow.update_with_windows(now.duration_since(last_frame).as_secs_f32(), &mut drifts);
        last_frame = now;
        sprites.clear();
        drifts.emit(&mut sprites);
        snow.emit(&mut sprites);

        let frame = recovery::draw(
            &mut renderer,
            || Renderer::new(overlay, sprites.len()),
            |renderer| renderer.draw(&sprites),
        );
        next_frame = match frame {
            Ok(()) => (next_frame + FRAME_INTERVAL).max(now),
            Err(error) if is_device_lost(&error) => Instant::now() + DEVICE_RETRY,
            Err(error) => return Err(error.into()),
        };
    }
}
