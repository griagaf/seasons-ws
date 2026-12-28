use seasons_core::Region;
use windows::{
    Win32::{
        Foundation::E_FAIL,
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

// SIDE and the layer count are compile-time dimensions of a small D3D11 texture.
#[allow(clippy::cast_possible_truncation)]
const SIDE_D3D: u32 = SIDE as u32;
#[allow(clippy::cast_possible_truncation)]
const ARRAY_D3D: u32 = Region::COUNT as u32;

fn texel_center(i: usize) -> f32 {
    let local = f32::from(u16::try_from(i).unwrap_or_default());
    let extent = f32::from(u16::try_from(SIDE).unwrap_or_default());
    (local + 0.5) * 2.0 / extent - 1.0
}

/// R8 stores a normalized byte. Rounding a clamped finite sample stays in 0..=255.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn unorm(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

// Matches the padded snowball quad in sprite.hlsl.
const BALL_SCALE: f32 = 1.25;

fn texels(region: Region) -> [u8; SIDE * SIDE] {
    std::array::from_fn(|index| {
        let x = texel_center(index % SIDE);
        let y = texel_center(index / SIDE);
        let (distance, softness) = match region {
            Region::Flake => (x.hypot(y), 0.75),
            Region::Drop => (x.hypot(y) - y * 0.22 + 0.24, 0.18),
            Region::Leaf => (x.abs() + y * y, 0.16),
            Region::Light => (x.hypot(y), 0.28),
            Region::Snowball => {
                let a = y.atan2(x);
                let curve = 0.016 * (3.0 * a + 0.4).sin() + 0.009 * (5.0 * a - 0.7).cos();
                // Store signed distance with the boundary at 0.5 for screen-space smoothing.
                let distance = 0.96 + curve - BALL_SCALE * x.hypot(y);
                return unorm(0.5 + 2.0 * distance);
            }
        };
        let falloff = ((0.95 - distance) / softness).clamp(0.0, 1.0);
        let alpha = falloff * falloff * (3.0 - 2.0 * falloff);
        unorm(alpha)
    })
}

pub fn texture_view(device: &ID3D11Device) -> Result<ID3D11ShaderResourceView> {
    let pixels = [
        Region::Flake,
        Region::Drop,
        Region::Leaf,
        Region::Light,
        Region::Snowball,
    ]
    .map(texels);
    let data: [_; Region::COUNT] = pixels.each_ref().map(|pixels| D3D11_SUBRESOURCE_DATA {
        pSysMem: pixels.as_ptr().cast(),
        SysMemPitch: SIDE_D3D,
        ..Default::default()
    });
    let desc = D3D11_TEXTURE2D_DESC {
        Width: SIDE_D3D,
        Height: SIDE_D3D,
        MipLevels: 1,
        ArraySize: ARRAY_D3D,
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
    let mask = texels(Region::Snowball);
    let p = |v: usize| texel_center(v) * BALL_SCALE;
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
