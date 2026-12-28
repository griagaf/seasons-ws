use seasons_platform::Overlay;
use windows::{
    Win32::{
        Foundation::E_FAIL,
        Graphics::{
            Direct3D11::{
                ID3D11Device, ID3D11DeviceContext, ID3D11RenderTargetView, ID3D11Texture2D,
            },
            DirectComposition::{
                DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget,
            },
            Dxgi::{DXGI_PRESENT, IDXGIDevice, IDXGISwapChain1},
        },
    },
    core::{Error, Interface, Result},
};

use crate::device;

pub struct Target<'window> {
    _composition_target: IDCompositionTarget,
    _composition_device: IDCompositionDevice,
    view: ID3D11RenderTargetView,
    swap_chain: IDXGISwapChain1,
    _overlay: &'window Overlay<'window>,
}

impl<'window> Target<'window> {
    pub fn new(device: &ID3D11Device, overlay: &'window Overlay<'_>) -> Result<Self> {
        let dxgi: IDXGIDevice = device.cast()?;
        let swap_chain = device::swap_chain(device, &dxgi, overlay.size())?;
        // SAFETY: The initialized composition swap chain has a renderable back buffer at slot 0.
        let back_buffer: ID3D11Texture2D = unsafe { swap_chain.GetBuffer(0)? };
        let mut view = None;
        // SAFETY: back_buffer belongs to device and view is writable.
        unsafe { device.CreateRenderTargetView(&back_buffer, None, Some(&raw mut view))? };
        let view = view.ok_or_else(|| Error::from_hresult(E_FAIL))?;
        let (target, composition) = attach(&dxgi, &swap_chain, overlay)?;
        Ok(Self {
            _composition_target: target,
            _composition_device: composition,
            view,
            swap_chain,
            _overlay: overlay,
        })
    }

    pub fn clear_and_bind(&self, context: &ID3D11DeviceContext) {
        // SAFETY: The view and context share one device. Flip-model Present unbinds the RTV.
        unsafe {
            context.OMSetRenderTargets(Some(&[Some(self.view.clone())]), None);
            context.ClearRenderTargetView(&self.view, &[0.0; 4]);
        }
    }

    pub fn present(&self) -> Result<()> {
        // SAFETY: The composition swap chain is live and used on its owning thread.
        unsafe { self.swap_chain.Present(1, DXGI_PRESENT(0)).ok() }
    }
}

fn attach(
    dxgi: &IDXGIDevice,
    swap_chain: &IDXGISwapChain1,
    overlay: &Overlay<'_>,
) -> Result<(IDCompositionTarget, IDCompositionDevice)> {
    // SAFETY: The overlay owns a live process-local HWND. The swap chain and DComp
    // device share the DXGI device; the visual and target use that DComp device.
    unsafe {
        let composition: IDCompositionDevice = DCompositionCreateDevice(dxgi)?;
        let target = composition.CreateTargetForHwnd(overlay.hwnd(), true)?;
        let visual = composition.CreateVisual()?;
        visual.SetContent(swap_chain)?;
        target.SetRoot(&visual)?;
        composition.Commit()?;
        Ok((target, composition))
    }
}
