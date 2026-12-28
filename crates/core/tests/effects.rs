// Fixture failures require the test-specific reason from expect.
#![allow(clippy::expect_used)]

//! End-to-end effects checks on deterministic scene snapshots.

use seasons_core::{Effect, Effects, Interactive, Rect, Region, Snow, Sprite, Window, World};
use std::time::Duration;

#[derive(Default)]
struct Dots {
    output: Vec<Sprite>,
    phase: f32,
    count: usize,
}

impl Effect for Dots {
    fn on_windows(&mut self, world: &World) {
        self.count = world.windows().len();
    }

    fn update(&mut self, input: seasons_core::FrameInput, world: &World) {
        let dt = input.seconds();
        self.phase += dt * f32::from(u16::try_from(world.size()[0]).expect("test width"));
        self.output.clear();
        for edge in world.edges() {
            if let Some((_, x, _)) = edge.crossing([self.phase, 0.0], [self.phase, 50.0]) {
                self.output.push(Sprite::new(
                    Region::LEAF,
                    [
                        x,
                        f32::from(i16::try_from(edge.window().bounds().top()).expect("test edge")),
                    ],
                    [f32::from(u16::try_from(self.count).expect("test window count")); 2],
                ));
            }
        }
    }
    fn sprites(&self) -> &[Sprite] {
        &self.output
    }
}

fn window(id: usize, left: i32, right: i32, top: i32) -> Window {
    Window::new(id, Rect::new(left, top, right, 60), 0)
}

#[test]
fn additional_layer_observes_occlusion_and_appends_after_snow() {
    let mut effects = seasons_core::default_scene(100, 60);
    effects.sync_at([window(2, 0, 20, 5), window(1, 0, 90, 15)], Duration::ZERO);
    effects.add(Dots::default());

    effects.frame(0.1, None);
    let ptr = effects.sprites().as_ptr();
    assert_eq!(
        effects.sprites().last().map(|s| (s.x(), s.y(), s.radii())),
        Some((10.0, 5.0, [2.0; 2]))
    );
    effects.frame(0.1, None);
    assert_eq!(
        effects.sprites().last().map(|s| (s.x(), s.y())),
        Some((20.0, 15.0))
    );
    effects.sync_at([], Duration::ZERO);
    effects.frame(0.1, None);
    assert!((1001..=1064).contains(&effects.sprites().len()));
    assert!(
        effects
            .sprites()
            .iter()
            .all(|sprite| sprite.profile().is_none())
    );
    for _ in 0..52 {
        effects.frame(0.05, None);
    }
    assert_eq!(effects.sprites().len(), 1000);
    assert_eq!(effects.sprites().as_ptr(), ptr);
}

#[test]
fn layered_snow_matches_the_standalone_effect_and_draw_order() {
    let mut effects = seasons_core::default_scene(120, 60);
    let mut snow = Snow::new(120, 60);
    let mut world = World::new(120, 60);

    for x in [30, 45, 70] {
        let windows = [window(2, x, x + 20, 10), window(1, 0, 120, 30)];
        effects.sync_at(windows, Duration::ZERO);
        world.sync_at(windows, Duration::ZERO);
        snow.on_windows(&world);
        for _ in 0..50 {
            effects.frame(0.05, None);
            Effect::update(&mut snow, seasons_core::FrameInput::new(0.05, None), &world);

            assert_eq!(effects.sprites(), snow.sprites());
        }
    }
}

#[test]
fn layers_receive_screen_local_gestures_and_release() {
    struct Capture(bool, Sprite);
    impl Interactive for Capture {
        fn drag(&mut self, world: &World, point: Option<[f32; 2]>) -> bool {
            assert_eq!(world.size(), [120, 60]);
            self.0 = point == Some([50., 40.]);
            self.0
        }
    }
    impl Effect for Capture {
        fn interactive(&mut self) -> Option<&mut dyn Interactive> {
            Some(self)
        }

        fn update(&mut self, _: seasons_core::FrameInput, _: &World) {}

        fn sprites(&self) -> &[Sprite] {
            if self.0 {
                std::slice::from_ref(&self.1)
            } else {
                &[]
            }
        }
    }

    let mut effects = seasons_core::default_scene(120, 60);
    assert!(!effects.mold(Some([50., 40.])));
    effects.add(Capture(false, Sprite::default()));
    effects.add(Capture(false, Sprite::default()));
    assert!(effects.mold(Some([50., 40.])));

    effects.frame(0.01, None);
    assert_eq!(effects.sprites().len(), 1002);
    assert!(!effects.mold(None));
    effects.frame(0.01, None);
    assert_eq!(effects.sprites().len(), 1000);
}

#[test]
fn foreground_is_transient_and_does_not_replace_the_single_layer() {
    let mut fx = seasons_core::default_scene(120, 60);
    assert_eq!(fx.sprites(), []);
    fx.frame(0.0, None);
    let snow = fx.sprites().to_vec();
    let base = fx.sprites().as_ptr();
    let mark = Sprite::default();
    fx.overlay([mark]);
    fx.overlay([mark]);
    assert_eq!(&fx.sprites()[..snow.len()], snow);
    assert_eq!(&fx.sprites()[snow.len()..], &[mark; 2]);
    fx.frame(0.0, None);
    assert_eq!(fx.sprites(), snow);
    assert_eq!(fx.sprites().as_ptr(), base);
}

#[test]
fn the_scene_only_instantiates_the_requested_layers() {
    let mut empty = Effects::new(1, 1, Vec::new());
    empty.frame(0.01, None);
    assert_eq!(empty.sprites(), []);
    let mut dots = Effects::new(100, 60, vec![Box::new(Dots::default())]);
    dots.sync_at([window(7, 0, 90, 15)], Duration::ZERO);
    dots.frame(0.1, None);
    assert_eq!(dots.sprites().len(), 1);
    assert_eq!(dots.sprites()[0].region(), Region::LEAF);
}

#[test]
fn invalid_intervals_discard_input_and_leave_the_snapshot_unchanged() {
    use seasons_core::{CursorPath, FrameInput};
    let path = CursorPath::new([1.0, 2.0], [3.0, 4.0]);
    for step in [0.0, -0.02, f32::INFINITY, f32::NAN] {
        assert_eq!(FrameInput::new(step, path), FrameInput::default());
    }
    let input = FrameInput::new(0.01, path);
    assert_eq!(input.cursor(), path);
    assert_eq!(input.seconds().to_bits(), 0.01_f32.to_bits());
}

#[test]
fn metadata_distinguishes_empty_controls_from_absent_layers() {
    let mut fx = seasons_core::default_scene(100, 100);
    fx.add(Dots::default());
    let snow = fx.params(0).expect("snow layer");
    assert_eq!(snow[0].key(), "count");
    assert_eq!(snow[0].initial(), 1000);
    assert_eq!(snow[0].normalize(1076), 1100);
    assert_eq!(fx.params(1), Some([].as_slice()));
    assert_eq!(fx.params(2), None);
}

#[test]
fn layer_declares_a_mask_without_an_enum_variant() {
    struct Custom;
    impl Effect for Custom {
        fn textures(&self) -> &'static [seasons_core::Mask] {
            static MASK: seasons_core::Mask = seasons_core::Mask::new(
                match Region::new(9, false) {
                    Some(id) => id,
                    None => panic!("reserved slot"),
                },
                |[x, y]| if x.abs() + y.abs() < 1.0 { 255 } else { 0 },
            );
            std::slice::from_ref(&MASK)
        }
        fn update(&mut self, _: seasons_core::FrameInput, _: &World) {}
        fn sprites(&self) -> &[Sprite] {
            &[]
        }
    }
    let mut fx = Effects::new(40, 40, vec![]);
    fx.add(Custom);
    let mask = fx
        .textures()
        .find(|m| m.region().slot() == 9)
        .expect("custom layer");
    assert_eq!(mask.sample([0., 0.]), 255);
    assert_eq!(mask.sample([0.75, 0.75]), 0);
}
