use std::{
    error::Error,
    time::{Duration, Instant},
};

use seasons_core::Snow;
use seasons_platform::Overlay;
use seasons_render::{Renderer, is_device_lost};

use crate::recovery;

const FRAME_INTERVAL: Duration = Duration::from_nanos(16_666_667);
const DEVICE_RETRY: Duration = Duration::from_millis(250);

pub fn run(overlay: &Overlay<'_>) -> Result<(), Box<dyn Error>> {
    let [width, height] = overlay.size();
    let mut snow = Snow::new(width, height);
    let mut sprites = Vec::new();
    snow.emit(&mut sprites);
    let capacity = sprites.len();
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

        snow.update(now.duration_since(last_frame).as_secs_f32());
        last_frame = now;
        sprites.clear();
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
