use windows::Win32::Foundation::E_INVALIDARG;
use windows::{
    Win32::{
        Foundation::E_FAIL,
        Graphics::{
            Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP,
            Direct3D11::{
                D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD,
                D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_INPUT_ELEMENT_DESC,
                D3D11_INPUT_PER_INSTANCE_DATA, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_VIEWPORT,
                ID3D11BlendState, ID3D11Device, ID3D11DeviceContext,
            },
            Dxgi::Common::{
                DXGI_FORMAT_R8G8B8A8_UINT, DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32G32_FLOAT,
                DXGI_FORMAT_R32G32B32A32_FLOAT,
            },
        },
    },
    core::{Error, Result, s},
};

use crate::{atlas, shader};

pub fn bind(
    device: &ID3D11Device,
    context: &ID3D11DeviceContext,
    [width, height]: [u32; 2],
    masks: impl Iterator<Item = &'static seasons_core::Mask>,
) -> Result<()> {
    let vertex_blob = shader::vertex()?;
    let pixel_blob = shader::pixel()?;
    let vertex_code = shader::bytes(&vertex_blob);
    let mut vertex = None;
    let mut pixel = None;
    let mut layout = None;
    let viewport = D3D11_VIEWPORT {
        Width: f32::from(u16::try_from(width).map_err(|_| Error::from_hresult(E_INVALIDARG))?),
        Height: f32::from(u16::try_from(height).map_err(|_| Error::from_hresult(E_INVALIDARG))?),
        MaxDepth: 1.0,
        ..Default::default()
    };
    let blend = blend(device)?;
    let atlas = atlas::texture_view(device, masks)?;
    let sampler = atlas::sampler(device)?;

    // SAFETY: Bytecode matches its shader stage and input layout. All COM outputs
    // are writable and the context and resources belong to the same device.
    unsafe {
        device.CreateVertexShader(vertex_code, None, Some(&raw mut vertex))?;
        device.CreatePixelShader(shader::bytes(&pixel_blob), None, Some(&raw mut pixel))?;
        device.CreateInputLayout(&layout_elements(), vertex_code, Some(&raw mut layout))?;
        context.IASetInputLayout(layout.as_ref());
        context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        context.VSSetShader(vertex.as_ref(), None);
        context.PSSetShader(pixel.as_ref(), None);
        context.PSSetShaderResources(0, Some(&[Some(atlas)]));
        context.PSSetSamplers(0, Some(&[Some(sampler)]));
        context.OMSetBlendState(&blend, None, u32::MAX);
        context.RSSetViewports(Some(&[viewport]));
    }
    Ok(())
}

pub(super) fn layout_elements() -> [D3D11_INPUT_ELEMENT_DESC; 4] {
    [
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: s!("BOUNDS"),
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
            ..Default::default()
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: s!("OPACITY"),
            Format: DXGI_FORMAT_R32_FLOAT,
            AlignedByteOffset: 16,
            InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
            ..Default::default()
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: s!("SHAPE"),
            Format: DXGI_FORMAT_R32G32_FLOAT,
            AlignedByteOffset: 20,
            InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
            ..Default::default()
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: s!("MATERIAL"),
            Format: DXGI_FORMAT_R8G8B8A8_UINT,
            AlignedByteOffset: 28,
            InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
            ..Default::default()
        },
    ]
}

fn blend(device: &ID3D11Device) -> Result<ID3D11BlendState> {
    let mut desc = D3D11_BLEND_DESC::default();
    desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: D3D11_BLEND_ONE,
        DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOp: D3D11_BLEND_OP_ADD,
        SrcBlendAlpha: D3D11_BLEND_ONE,
        DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
        BlendOpAlpha: D3D11_BLEND_OP_ADD,
        RenderTargetWriteMask: u8::try_from(D3D11_COLOR_WRITE_ENABLE_ALL.0).unwrap_or_default(),
    };
    let mut blend = None;
    // SAFETY: The blend descriptor and the writable output slot live through the call.
    unsafe { device.CreateBlendState(&raw const desc, Some(&raw mut blend))? };
    blend.ok_or_else(|| Error::from_hresult(E_FAIL))
}
