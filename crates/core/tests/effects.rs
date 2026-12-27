use seasons_core::{Effect, Effects, Rect, Region, Snow, Sprite, Window, WindowDrifts, World};

#[derive(Default)]
struct Dots {
    phase: f32,
    count: usize,
}

impl Effect for Dots {
    fn on_windows(&mut self, world: &World) {
        self.count = world.windows().len();
    }

    fn update(&mut self, dt: f32, world: &World) {
        self.phase += dt * world.size()[0] as f32;
    }

    fn emit(&self, world: &World, out: &mut Vec<Sprite>) {
        for edge in world.edges() {
            if let Some((_, x, _)) = edge.crossing([self.phase, 0.0], [self.phase, 50.0]) {
                out.push(Sprite {
                    region: Region::Leaf,
                    x,
                    y: edge.window.bounds.top as f32,
                    radii: [self.count as f32; 2],
                    ..Default::default()
                });
            }
        }
    }
}

fn window(id: usize, left: i32, right: i32, top: i32) -> Window {
    Window {
        id,
        corner: 0,
        bounds: Rect {
            left,
            top,
            right,
            bottom: 60,
        },
    }
}

#[test]
fn additional_layer_observes_occlusion_and_appends_after_snow() {
    let mut effects = Effects::new(100, 60);
    effects.sync([window(2, 0, 20, 5), window(1, 0, 90, 15)]);
    effects.add(Dots::default());
    let mut out = Vec::with_capacity(1200);
    let ptr = out.as_ptr();
    effects.frame(0.1, &mut out);
    assert_eq!(
        out.last().map(|s| (s.x, s.y, s.radii)),
        Some((10.0, 5.0, [2.0; 2]))
    );
    effects.frame(0.1, &mut out);
    assert_eq!(out.last().map(|s| (s.x, s.y)), Some((20.0, 15.0)));
    effects.sync([]);
    effects.frame(0.1, &mut out);
    assert!((1001..=1064).contains(&out.len()));
    assert!(out.iter().all(|sprite| sprite.profile.is_none()));
    for _ in 0..52 {
        effects.frame(0.05, &mut out);
    }
    assert_eq!(out.len(), 1000);
    assert_eq!(out.as_ptr(), ptr);
}

#[test]
fn layered_snow_matches_the_original_simulation_and_draw_order() {
    let mut effects = Effects::new(120, 60);
    let mut snow = Snow::new(120, 60);
    let mut drifts = WindowDrifts::new(120, 60);
    let mut actual = Vec::new();
    let mut expected = Vec::new();
    for x in [30, 45, 70] {
        let windows = [window(2, x, x + 20, 10), window(1, 0, 120, 30)];
        effects.sync(windows);
        drifts.sync(&windows);
        for _ in 0..50 {
            effects.frame(0.05, &mut actual);
            snow.update_with_windows(0.05, &mut drifts);
            expected.clear();
            drifts.emit(&mut expected);
            snow.emit(&mut expected);
            assert_eq!(actual, expected);
        }
    }
}

#[test]
fn layers_receive_screen_local_gestures_and_release() {
    struct Capture(bool);
    impl Effect for Capture {
        fn mold(&mut self, world: &World, point: Option<[f32; 2]>) -> bool {
            assert_eq!(world.size(), [120, 60]);
            self.0 = point == Some([50., 40.]);
            self.0
        }

        fn update(&mut self, _: f32, _: &World) {}

        fn emit(&self, _: &World, out: &mut Vec<Sprite>) {
            if self.0 {
                out.push(Sprite::default());
            }
        }
    }

    let mut effects = Effects::new(120, 60);
    assert!(!effects.mold(Some([50., 40.])));
    effects.add(Capture(false));
    effects.add(Capture(false));
    assert!(effects.mold(Some([50., 40.])));
    let mut out = Vec::new();
    effects.frame(0.01, &mut out);
    assert_eq!(out.len(), 1002);
    assert!(!effects.mold(None));
    effects.frame(0.01, &mut out);
    assert_eq!(out.len(), 1000);
}
