//! A configurable second layer following the effect author's guide.

use seasons_core::{Effect, FrameInput, Mask, ParamSpec, Region, Sprite, World};

const DIAMOND: Region = match Region::new(17, false) {
    Some(id) => id,
    None => panic!("The diamond must fit in the atlas"),
};
const BRIGHTNESS: ParamSpec = match ParamSpec::new(
    "brightness",
    ["Brightness (%)", "Яркость (%)"],
    [0, 100],
    10,
    60,
) {
    Some(param) => param,
    None => panic!("The default brightness must lie on the control grid"),
};

struct Beacon {
    brightness: i32,
    output: [Sprite; 1],
}

impl Default for Beacon {
    fn default() -> Self {
        Self {
            brightness: BRIGHTNESS.initial(),
            output: [Sprite::default()],
        }
    }
}

impl Effect for Beacon {
    fn textures(&self) -> &'static [Mask] {
        static MASKS: [Mask; 1] = [Mask::new(DIAMOND, |[x, y]| {
            if x.abs() + y.abs() <= 1.0 { 255 } else { 0 }
        })];
        &MASKS
    }

    fn params(&self) -> &'static [ParamSpec] {
        &[BRIGHTNESS]
    }

    fn apply(&mut self, spec: ParamSpec, value: i32) -> bool {
        if spec != BRIGHTNESS {
            return false;
        }
        self.brightness = spec.normalize(value);
        true
    }

    fn update(&mut self, _: FrameInput, _: &World) {
        let level = u8::try_from(self.brightness).unwrap_or_default();
        self.output[0] = Sprite::new(DIAMOND, [20., 20.], [4.; 2])
            .painted([252, 190, 43], f32::from(level) / 100.);
    }
    fn sprites(&self) -> &[Sprite] {
        &self.output
    }
}

#[test]
fn beacon_changes_brightness_without_changing_the_snow() -> Result<(), std::num::TryFromIntError> {
    let mut scene = seasons_core::default_scene(640, 480);
    scene.add(Beacon::default());
    let mut reference = seasons_core::default_scene(640, 480);
    assert_eq!(scene.params(1), Some([BRIGHTNESS].as_slice()));
    assert_eq!(scene.set_param(1, "count", 500), None);
    assert!(
        scene
            .textures()
            .any(|m| m.region() == DIAMOND && m.sample([0., 0.]) == 255)
    );
    for (value, expected) in [(None, 60), (Some(76), 80), (Some(-1), 0), (Some(200), 100)] {
        if let Some(raw) = value {
            assert_eq!(scene.set_param(1, "brightness", raw), Some(expected));
        }
        scene.frame(0.016, None);
        reference.frame(0.016, None);
        let Some((lamp, snow)) = scene.sprites().split_last() else {
            panic!("missing layer");
        };
        assert_eq!(snow, reference.sprites());
        assert_eq!(lamp.region(), DIAMOND);
        assert_eq!(
            lamp.opacity().to_bits(),
            (f32::from(u8::try_from(expected)?) / 100.).to_bits()
        );
    }
    Ok(())
}
