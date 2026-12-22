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

fn texels() -> [u8; SIDE * SIDE] {
    std::array::from_fn(|index| {
        let x = ((index % SIDE) as f32 + 0.5) * 2.0 / SIDE as f32 - 1.0;
        let y = ((index / SIDE) as f32 + 0.5) * 2.0 / SIDE as f32 - 1.0;
        let falloff = ((0.95 - x.hypot(y)) / 0.75).clamp(0.0, 1.0);
        let alpha = falloff * falloff * (3.0 - 2.0 * falloff);
        (alpha * 255.0).round() as u8
    })
}

pub fn texture_view(device: &ID3D11Device) -> Result<ID3D11ShaderResourceView> {
    let pixels = texels();
    let data = D3D11_SUBRESOURCE_DATA {
        pSysMem: pixels.as_ptr().cast(),
        SysMemPitch: SIDE as u32,
        ..Default::default()
    };
    let desc = D3D11_TEXTURE2D_DESC {
        Width: SIDE as u32,
        Height: SIDE as u32,
        MipLevels: 1,
        ArraySize: 1,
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
    // SAFETY: The descriptor defines one R8 subresource with SIDE rows of SIDE initialized bytes.
    unsafe { device.CreateTexture2D(&desc, Some(&data), Some(&mut texture))? };
    let texture = texture.ok_or_else(|| Error::from_hresult(E_FAIL))?;
    let mut view = None;
    // SAFETY: This texture was created with shader-resource binding; the output slot is writable.
    unsafe { device.CreateShaderResourceView(&texture, None, Some(&mut view))? };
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
    unsafe { device.CreateSamplerState(&desc, Some(&mut sampler))? };
    sampler.ok_or_else(|| Error::from_hresult(E_FAIL))
}
