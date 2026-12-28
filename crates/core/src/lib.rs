#![warn(missing_docs)]
#![forbid(unsafe_code)]

//! Pure effect simulation and monitor-local scene geometry.

mod cursor;
mod drift;
mod effect;
pub mod gesture;
mod masks;
mod motion;
mod params;
mod pixels;
mod snow;
mod sprite;
mod sprite_buffer;
mod window;
mod window_drifts;
mod world;
pub use world::{Edge, World};

pub use cursor::{Cursor, CursorPath};
use drift::SnowProfile;
pub use effect::{Effect, Effects, FrameInput, Interactive};
pub use masks::{Mask, Region, SNOW_MASKS};
pub use motion::Motion;
pub use params::ParamSpec;
pub use snow::Snow;
pub use sprite::{Crest, Primitive, Quad, Sprite};
use sprite_buffer::SpriteBuffer;
pub use window::{Rect, Window};
#[cfg(test)]
use window_drifts::fixture::WindowDrifts;

/// Assembles the default scene for a monitor measured in physical pixels.
///
/// # Examples
/// ```
/// use seasons_core::default_scene;
/// let mut scene=default_scene(640,480);
/// scene.frame(1.0/60.0,None);
/// assert!(!scene.sprites().is_empty());
/// ```
#[must_use]
pub fn default_scene(width: u32, height: u32) -> Effects {
    scene(width, height, Snow::new(width, height))
}

fn scene(width: u32, height: u32, snow: Snow) -> Effects {
    Effects::new(width, height, vec![Box::new(snow)])
}

/// Assembles one scene per physical display in input order, sharing a desktop budget.
/// Each zero extent counts as one pixel. An empty desktop yields no scenes.
#[must_use]
pub fn desktop_scenes(sizes: impl IntoIterator<Item = [u32; 2]>) -> Vec<Effects> {
    let screens: Vec<_> = sizes.into_iter().collect();
    let area = |[w, h]: [u32; 2]| u128::from(w.max(1)) * u128::from(h.max(1));
    let total = screens.iter().copied().map(area).sum();
    let mut previous = 0;
    screens
        .into_iter()
        .map(|size| {
            let [w, h] = size;
            let pixels = area(size);
            let snow = Snow::new(w, h).distributed(previous, pixels, total);
            previous += pixels;
            scene(w, h, snow)
        })
        .collect()
}
