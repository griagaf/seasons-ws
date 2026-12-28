use crate::{CursorPath, Effect, Rect, Snow, Window, World};
use std::time::Duration;

fn pass(dt: f32, from: [f32; 2], to: [f32; 2]) -> Vec<f32> {
    let mut world = World::new(800, 600);
    world.sync_at(
        [Window {
            id: 1,
            corner: 0,
            bounds: Rect {
                left: 100,
                top: 100,
                right: 160,
                bottom: 200,
            },
        }],
        Duration::ZERO,
    );
    let mut snow = Snow::new(800, 600);
    snow.on_windows(&world);
    for x in (103..160).step_by(6) {
        let x = crate::pixels::Pixels::px(x);
        assert!(snow.profiles.settle(&world, [x, 99.0], [x, 101.0]));
    }

    Effect::update(
        &mut snow,
        crate::FrameInput::new(dt, Some(CursorPath { from, to })),
        &world,
    );
    let sprites = crate::SpriteBuffer::default();
    let sprites = snow.profiles.emit(&world, sprites);
    let sprites = sprites.into_vec();
    sprites
        .iter()
        .filter(|s| s.profile().is_none())
        .map(|s| s.x)
        .collect()
}

#[test]
fn only_a_fast_frame_at_snow_height_sends_clumps_along_the_stroke() {
    let left = [109.0, 99.0];
    let right = [139.0, 99.0];
    assert_eq!(pass(0.05, left, right), []);
    assert_eq!(pass(0.02, [109.0, 90.0], [139.0, 90.0]), []);
    assert_eq!(pass(0.2, left, [409.0, 99.0]), []);
    assert_eq!(
        pass(0.02, left, right),
        [112., 118., 124., 130., 136., 142.]
    );
    assert_eq!(
        pass(0.02, right, left),
        [106., 112., 118., 124., 130., 136.]
    );
}
