//! Validation at both ends of a parameter grid.

use seasons_core::ParamSpec;

#[test]
fn rejects_empty_or_unaligned_grids() {
    let spec =
        |bounds, step, start| ParamSpec::new("sample", ["Sample", "Пример"], bounds, step, start);
    for (bounds, step, initial) in [
        ([1, 1], 1, 1),
        ([0, 5], -1, 2),
        ([0, 5], 0, 0),
        ([0, 5], 2, 2),
        ([-5, 5], 2, 0),
        ([-5, 5], 1, 6),
    ] {
        assert_eq!(spec(bounds, step, initial), None);
    }
    let Some(values) = spec([-5, 5], 2, 1) else {
        panic!("valid alternating grid")
    };
    assert_eq!(values.normalize(i32::MIN), -5);
    assert_eq!(values.normalize(i32::MAX), 5);
    assert_eq!(values.normalize(0), 1);
    let Some(whole) = spec([i32::MIN, i32::MAX], 1, 0) else {
        panic!("valid full range")
    };
    assert_eq!(whole.normalize(i32::MAX), i32::MAX);
    assert_eq!(whole.normalize(i32::MIN), i32::MIN);
}
