use seasons_core::Mask;
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG},
        Graphics::{
            Direct3D11::{
                D3D11_BIND_SHADER_RESOURCE, D3D11_COMPARISON_NEVER,
                D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_SAMPLER_DESC, D3D11_SUBRESOURCE_DATA,
                D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE2D_DESC, D3D11_USAGE_IMMUTABLE,
                ID3D11Device, ID3D11SamplerState, ID3D11ShaderResourceView,
            },
            Dxgi::Common::{DXGI_FORMAT_R8_UNORM, DXGI_SAMPLE_DESC},
        },
    },
    core::{Error, Result},
};

const SIDE: usize = 32;

#[allow(clippy::cast_possible_truncation)]
const SIDE_D3D: u32 = SIDE as u32;

fn texel_center(i: usize) -> f32 {
    let local = f32::from(u16::try_from(i).unwrap_or_default());
    let extent = f32::from(u16::try_from(SIDE).unwrap_or_default());
    (local + 0.5) * 2.0 / extent - 1.0
}

fn texels(mask: &Mask) -> [u8; SIDE * SIDE] {
    std::array::from_fn(|index| {
        let x = texel_center(index % SIDE);
        let y = texel_center(index / SIDE);
        mask.sample([x, y])
    })
}

/// Texture data is collected once per device creation, never during upload.
fn layers(masks: impl Iterator<Item = &'static Mask>) -> Result<Vec<[u8; SIDE * SIDE]>> {
    let mut pixels = Vec::new();
    let mut occupied: [Option<&Mask>; 128] = [None; 128];
    for mask in masks {
        let slot = usize::from(mask.region().slot());
        if let Some(previous) = occupied[slot] {
            if std::ptr::eq(previous, mask) {
                continue;
            }
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        occupied[slot] = Some(mask);
        if pixels.len() <= slot {
            pixels.resize(slot + 1, [0; SIDE * SIDE]);
        }
        pixels[slot] = texels(mask);
    }
    if pixels.is_empty() {
        pixels.push([0; SIDE * SIDE]);
    }
    Ok(pixels)
}

pub fn texture_view(
    device: &ID3D11Device,
    masks: impl Iterator<Item = &'static Mask>,
) -> Result<ID3D11ShaderResourceView> {
    let pixels = layers(masks)?;
    let data: Vec<_> = pixels
        .iter()
        .map(|pixels| D3D11_SUBRESOURCE_DATA {
            pSysMem: pixels.as_ptr().cast(),
            SysMemPitch: SIDE_D3D,
            ..Default::default()
        })
        .collect();
    let desc = D3D11_TEXTURE2D_DESC {
        Width: SIDE_D3D,
        Height: SIDE_D3D,
        MipLevels: 1,
        ArraySize: u32::try_from(data.len()).map_err(|_| Error::from_hresult(E_INVALIDARG))?,
        Format: DXGI_FORMAT_R8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        ..Default::default()
    };
    let mut texture = None;
    // SAFETY: Each array layer has SIDE rows of SIDE live R8 bytes until creation returns.
    unsafe {
        device.CreateTexture2D(&raw const desc, Some(data.as_ptr()), Some(&raw mut texture))?;
    };
    let texture = texture.ok_or_else(|| Error::from_hresult(E_FAIL))?;
    let mut view = None;
    // SAFETY: This texture was created with shader-resource binding; the output slot is writable.
    unsafe { device.CreateShaderResourceView(&texture, None, Some(&raw mut view))? };
    view.ok_or_else(|| Error::from_hresult(E_FAIL))
}

pub fn sampler(device: &ID3D11Device) -> Result<ID3D11SamplerState> {
    let desc = D3D11_SAMPLER_DESC {
        Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
        MaxAnisotropy: 1,
        ComparisonFunc: D3D11_COMPARISON_NEVER,
        ..Default::default()
    };
    let mut sampler = None;
    // SAFETY: The sampler descriptor is initialized and sampler is a writable output slot.
    unsafe { device.CreateSamplerState(&raw const desc, Some(&raw mut sampler))? };
    sampler.ok_or_else(|| Error::from_hresult(E_FAIL))
}

#[cfg(test)]
#[test]
fn dense_snow_has_a_continuous_round_outline_with_a_small_variation() {
    let mask = texels(&seasons_core::SNOW_MASKS[1]);
    let p = |v: usize| texel_center(v) * seasons_core::Region::DISTANCE_SCALE;
    let mut min_radius = 1.0_f32;
    let mut max_radius = 0.0_f32;
    for (i, &sample) in mask.iter().enumerate() {
        let r = p(i % SIDE).hypot(p(i / SIDE));
        if r < 0.68 {
            assert_eq!(sample, 255);
        }
        if r > 1.24 {
            assert_eq!(sample, 0);
        }
        if r < 0.93 {
            assert!(sample > 127);
        }
        if r > 0.99 {
            assert!(sample < 128);
        }
        if (1..255).contains(&sample) {
            let radius = r + (f32::from(sample) / 255.0 - 0.5) * 0.5;
            min_radius = min_radius.min(radius);
            max_radius = max_radius.max(radius);
        }
    }
    assert!((0.03..0.055).contains(&(max_radius - min_radius)));
}

#[test]
fn sparse_upload_keeps_slot_numbers_and_rejects_conflicting_bindings() {
    static SAMPLE: Mask = Mask::new(
        match seasons_core::Region::new(12, false) {
            Some(id) => id,
            None => panic!("reserved slot"),
        },
        |_| 37,
    );
    static CONFLICT: Mask = Mask::new(
        match seasons_core::Region::new(12, false) {
            Some(id) => id,
            None => panic!("reserved slot"),
        },
        |_| 46,
    );
    let pixels = layers([&SAMPLE, &SAMPLE].into_iter()).expect("shared mask");
    assert_eq!(pixels.len(), 13);
    assert_eq!(pixels[0], [0; SIDE * SIDE]);
    assert_eq!(pixels[12], [37; SIDE * SIDE]);
    assert!(layers([&SAMPLE, &CONFLICT].into_iter()).is_err());
}
