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
