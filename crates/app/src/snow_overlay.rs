use std::{
    error::Error,
    time::{Duration, Instant},
};

use seasons_core::{Drift, Snow};
use seasons_platform::{ActiveEdge, ActiveWindowId, Overlay};
use seasons_render::{Renderer, is_device_lost};

use crate::recovery;

const FRAME_INTERVAL: Duration = Duration::from_nanos(16_666_667);
const DEVICE_RETRY: Duration = Duration::from_millis(250);

pub fn run(overlay: &Overlay<'_>) -> Result<(), Box<dyn Error>> {
    let [width, height] = overlay.size();
    let mut snow = Snow::new(width, height);
    let mut drift = Drift::new(width);
    let mut previous_window = None;
    let capacity = snow.sprite_count() + drift.max_sprites();
    let mut sprites = Vec::with_capacity(capacity);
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

        place_drift(&mut drift, &mut previous_window, overlay.active_edge());
        snow.update_with_drift(now.duration_since(last_frame).as_secs_f32(), &mut drift);
        last_frame = now;
        sprites.clear();
        drift.emit(&mut sprites);
        snow.emit(&mut sprites);

        let frame = recovery::draw(
            &mut renderer,
            || Renderer::new(overlay, capacity),
            |renderer| renderer.draw(&sprites),
        );
        next_frame = match frame {
            Ok(()) => (next_frame + FRAME_INTERVAL).max(now),
            Err(error) if is_device_lost(&error) => Instant::now() + DEVICE_RETRY,
            Err(error) => return Err(error.into()),
        };
    }
}

fn place_drift(
    drift: &mut Drift,
    previous_window: &mut Option<ActiveWindowId>,
    edge: Option<ActiveEdge>,
) {
    let window = edge.map(|edge| edge.window);
    if window != *previous_window {
        drift.clear();
        *previous_window = window;
    }
    let (x, y) = edge.map_or((0..0, 0), |edge| (edge.x_start..edge.x_end, edge.y));
    drift.set_edge(x, y);
}
