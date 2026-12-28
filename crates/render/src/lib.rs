#![warn(missing_docs)]
//! Renders sprite layers with `Direct3D` 11 and `DirectComposition`.

mod atlas;
mod device;
mod instances;
mod pipeline;
mod shader;
mod target;

pub use windows::core::Error as RenderError;

use seasons_core::Sprite;
use seasons_platform::Overlay;
use windows::{
    Win32::{
        Foundation::E_INVALIDARG,
        Graphics::{
            Direct3D11::{ID3D11Device, ID3D11DeviceContext},
            Dxgi::{DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET},
        },
    },
    core::{Error, HRESULT, Result},
};

use crate::{instances::InstanceBuffer, target::Target};

// d3dumddi.h: Present can return the driver HRESULT as well as the DXGI HRESULT.
const D3DDDIERR_DEVICEREMOVED: HRESULT = HRESULT(0x8876_0870_u32.cast_signed());

/// Owns the device and composition target for one borrowed overlay.
pub struct Renderer<'window> {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    target: Target<'window>,
    instances: InstanceBuffer,
    clip_scale: [f32; 2],
}

impl<'window> Renderer<'window> {
    /// The overlay and its Win32 thread must remain available until the renderer is dropped.
    ///
    /// # Errors
    /// Returns a native error on invalid dimensions or resource creation failure.
    pub fn new(
        overlay: &'window Overlay<'_>,
        capacity: usize,
        masks: impl Iterator<Item = &'static seasons_core::Mask>,
    ) -> Result<Self> {
        let [width, height] = overlay.size();
        if width == 0 || height == 0 {
            return Err(Error::new(E_INVALIDARG, "Empty overlay surface"));
        }

        let (device, context) = device::create()?;
        let instances = InstanceBuffer::new(&device, capacity)?;
        pipeline::bind(&device, &context, [width, height], masks)?;
        instances.bind(&context);
        let target = Target::new(&device, overlay)?;
        Ok(Self {
            device,
            context,
            target,
            instances,
            clip_scale: [width, height].map(clip_scale),
        })
    }

    /// Presents the ordered frame, including a transparent clear for an empty slice.
    ///
    /// # Errors
    /// Returns an upload, resize or presentation failure, including device removal.
    pub fn draw(&mut self, sprites: &[Sprite]) -> Result<()> {
        self.instances
            .reserve(&self.device, &self.context, sprites.len())?;
        self.target.clear_and_bind(&self.context);
        if !sprites.is_empty() {
            let count = self
                .instances
                .upload(&self.context, sprites, self.clip_scale)?;
            // SAFETY: Pipeline and instance buffer are bound. The upload supplied count instances.
            unsafe { self.context.DrawInstanced(4, count, 0, 0) };
        }
        self.target.present()
    }
}

#[must_use]
/// Reports device removal and reset errors requiring a fresh renderer.
pub fn is_device_lost(error: &Error) -> bool {
    matches!(
        error.code(),
        DXGI_ERROR_DEVICE_REMOVED | DXGI_ERROR_DEVICE_RESET | D3DDDIERR_DEVICEREMOVED
    )
}

#[test]
fn classifies_device_loss_without_retrying_invalid_calls() {
    for code in [
        DXGI_ERROR_DEVICE_REMOVED,
        DXGI_ERROR_DEVICE_RESET,
        D3DDDIERR_DEVICEREMOVED,
    ] {
        assert!(is_device_lost(&Error::from_hresult(code)));
    }
    assert!(!is_device_lost(&Error::from_hresult(E_INVALIDARG)));
}

/// Converts a monitor extent to normalized device units per physical pixel.
/// The preceding size check rejects zero. D3D11 surfaces fit in 24 accurate bits.
#[allow(clippy::cast_precision_loss)]
fn clip_scale(pixels: u32) -> f32 {
    2.0 / pixels as f32
}
