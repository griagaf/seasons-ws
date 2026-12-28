//! Public controls for the snow simulation in integer display units.

use crate::ParamSpec;

const fn control(
    key: &'static str,
    labels: [&'static str; 2],
    range: [i32; 2],
    step: i32,
    initial: i32,
) -> ParamSpec {
    match ParamSpec::new(key, labels, range, step, initial) {
        Some(spec) => spec,
        None => panic!("Snow control definitions must use aligned endpoints and defaults"),
    }
}

pub(super) const CONTROLS: [ParamSpec; 5] = [
    control("count", ["Flakes", "Количество"], [0, 4000], 50, 1000),
    control("speed", ["Speed (%)", "Скорость (%)"], [0, 300], 5, 100),
    control("size", ["Size (%)", "Размер (%)"], [25, 200], 5, 100),
    control(
        "opacity",
        ["Opacity (%)", "Непрозрачность (%)"],
        [0, 100],
        1,
        100,
    ),
    control("wind", ["Wind (%)", "Сила ветра (%)"], [0, 300], 5, 100),
];

pub(super) fn ratio(percent: i32) -> f32 {
    f32::from(u16::try_from(percent).unwrap_or(100)) / 100.0
}

impl super::Snow {
    pub(super) fn configure(&mut self, spec: crate::ParamSpec, value: i32) -> bool {
        let Some(control) = CONTROLS.iter().find(|c| c.key() == spec.key()) else {
            return false;
        };
        let value = control.normalize(value);
        match control.key() {
            "count" => {
                self.active = self.share.count(value.cast_unsigned() as usize);
                self.pending[self.active..].fill([0.0; 2]);
            }
            "speed" => self.speed = ratio(value),
            "size" => self.scale = ratio(value),
            "opacity" => self.opacity = ratio(value),
            "wind" => self.wind_strength = ratio(value),
            _ => return false,
        }
        true
    }

    pub(super) fn rebuild(&mut self, world: &crate::World) {
        self.output.clear();
        self.output = self.profiles.emit(world, std::mem::take(&mut self.output));
        self.output.reserve(super::MAX_FLAKES);
        if self.scale.to_bits() == 1.0_f32.to_bits() && self.opacity.to_bits() == 1.0_f32.to_bits()
        {
            self.output.append(&self.sprites[..self.active]);
            return;
        }
        self.output.extend(
            self.sprites[..self.active]
                .iter()
                .copied()
                .map(|mut sprite| {
                    sprite.radii = sprite.radii.map(|radius| radius * self.scale);
                    sprite.opacity *= self.opacity;
                    sprite
                }),
        );
    }
}
