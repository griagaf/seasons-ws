// The packed profile and shape fields must preserve every input bit.
#![allow(clippy::float_cmp)]

use super::{MAX_CAPACITY, next_capacity};

#[test]
fn grows_only_when_required() {
    assert_eq!(next_capacity(1000, 0), 1000);
    assert_eq!(next_capacity(1000, 1000), 1000);
    assert_eq!(next_capacity(1000, 1001), 2000);
    assert_eq!(next_capacity(1000, 6000), 6000);
}

#[test]
fn bounds_geometric_growth_without_truncating_the_request() {
    assert_eq!(next_capacity(MAX_CAPACITY - 1, MAX_CAPACITY), MAX_CAPACITY);
    assert_eq!(
        next_capacity(MAX_CAPACITY, MAX_CAPACITY + 1),
        MAX_CAPACITY + 1
    );
}

#[test]
fn layout_matches_shader_input_and_preserves_strip_precision() {
    use super::Instance;
    use std::mem::{offset_of, size_of};
    assert_eq!(size_of::<Instance>(), 32);
    let offsets = crate::pipeline::layout_elements().map(|e| e.AlignedByteOffset as usize);
    assert_eq!(
        offsets,
        [
            offset_of!(Instance, bounds),
            offset_of!(Instance, opacity),
            offset_of!(Instance, shape),
            offset_of!(Instance, material),
        ]
    );
    let strip = seasons_core::Sprite::default()
        .strip([0.0, 3.125], true)
        .painted([255; 3], 0.85);
    let packed = Instance::pack(&strip, [0.1, 0.2]);
    assert_eq!(packed.shape, [0.0, 3.125]);
    assert_eq!(packed.opacity, -0.85);
}

#[test]
fn atlas_layers_cover_exactly_the_available_indices() {
    use seasons_core::{Region, Sprite};
    let layers = [
        Region::Flake,
        Region::Drop,
        Region::Leaf,
        Region::Light,
        Region::Snowball,
    ];
    assert_eq!(layers.len(), Region::COUNT);
    for (index, region) in layers.into_iter().enumerate() {
        let sprite = Sprite::new(region, [0.0; 2], [3.0, 7.0])
            .rotated(-1.25)
            .painted([9, 17, 234], 0.376);
        let packed = super::Instance::pack(&sprite, [0.25, 0.5]);
        assert_eq!(packed.bounds, [-1.0, 1.0, 0.75, 3.5]);
        assert_eq!(
            packed.material,
            [
                9,
                17,
                234,
                u8::try_from(index).expect("atlas index fits a byte")
                    | if index == 4 { 128 } else { 0 }
            ]
        );
        assert_eq!(packed.shape, [-1.25, -0.5]);
        assert_eq!(packed.opacity.to_bits(), sprite.opacity().to_bits());
    }
}
