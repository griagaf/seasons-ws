use std::mem::size_of;

use seasons_core::{Primitive, Sprite};
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG},
        Graphics::Direct3D11::{
            D3D11_BIND_VERTEX_BUFFER, D3D11_BUFFER_DESC, D3D11_CPU_ACCESS_WRITE,
            D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE, D3D11_USAGE_DYNAMIC, ID3D11Buffer,
            ID3D11Device, ID3D11DeviceContext,
        },
    },
    core::{Error, Result},
};

#[cfg(test)]
mod tests;

#[repr(C)]
struct Instance {
    bounds: [f32; 4],
    opacity: f32,
    shape: [f32; 2],
    material: [u8; 4],
}

impl Instance {
    fn pack(sprite: &Sprite, [scale_x, scale_y]: [f32; 2]) -> Self {
        let [red, green, blue] = sprite.tint();
        let (shape, opacity, layer) = match sprite.primitive() {
            Primitive::Atlas(q) => (
                [q.rotation(), -scale_x / scale_y],
                sprite.opacity(),
                q.region().packed(),
            ),
            Primitive::Strip(c) => {
                let opacity = if c.inverted() {
                    -sprite.opacity()
                } else {
                    sprite.opacity()
                };
                (c.heights(), opacity, 0)
            }
        };
        Self {
            bounds: [
                sprite.x() * scale_x - 1.0,
                1.0 - sprite.y() * scale_y,
                sprite.radii()[0] * scale_x,
                sprite.radii()[1] * scale_y,
            ],
            opacity,
            shape,
            material: [red, green, blue, layer],
        }
    }
}

const MAX_CAPACITY: usize = u32::MAX as usize / size_of::<Instance>();

pub struct InstanceBuffer {
    buffer: ID3D11Buffer,
    capacity: usize,
}

impl InstanceBuffer {
    pub fn new(device: &ID3D11Device, capacity: usize) -> Result<Self> {
        let bytes = capacity
            .checked_mul(size_of::<Instance>())
            .and_then(|bytes| u32::try_from(bytes).ok())
            .filter(|&bytes| bytes != 0)
            .ok_or_else(|| Error::from_hresult(E_INVALIDARG))?;
        let desc = D3D11_BUFFER_DESC {
            ByteWidth: bytes,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_VERTEX_BUFFER.0.cast_unsigned(),
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0.cast_unsigned(),
            ..Default::default()
        };
        let mut buffer = None;
        // SAFETY: The dynamic vertex-buffer descriptor is initialized and buffer is writable.
        unsafe { device.CreateBuffer(&raw const desc, None, Some(&raw mut buffer))? };
        let buffer = buffer.ok_or_else(|| Error::from_hresult(E_FAIL))?;
        Ok(Self { buffer, capacity })
    }

    pub fn reserve(
        &mut self,
        device: &ID3D11Device,
        context: &ID3D11DeviceContext,
        required: usize,
    ) -> Result<()> {
        let capacity = next_capacity(self.capacity, required);
        if capacity != self.capacity {
            let replacement = Self::new(device, capacity)?;
            replacement.bind(context);
            *self = replacement;
        }
        Ok(())
    }

    pub fn bind(&self, context: &ID3D11DeviceContext) {
        let buffer = Some(self.buffer.clone());
        let stride = u32::try_from(size_of::<Instance>()).unwrap_or_default();
        // SAFETY: Buffer belongs to context's device and the three arrays have one entry each.
        unsafe {
            context.IASetVertexBuffers(
                0,
                1,
                Some(&raw const buffer),
                Some(&raw const stride),
                Some(&0),
            );
        };
    }

    pub fn upload(
        &self,
        context: &ID3D11DeviceContext,
        sprites: &[Sprite],
        [scale_x, scale_y]: [f32; 2],
    ) -> Result<u32> {
        if sprites.len() > self.capacity {
            return Err(Error::new(
                E_INVALIDARG,
                "Too many sprites for the instance buffer",
            ));
        }
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: Buffer belongs to the context, is dynamic and allows CPU writes to subresource 0.
        unsafe {
            context.Map(
                &self.buffer,
                0,
                D3D11_MAP_WRITE_DISCARD,
                0,
                Some(&raw mut mapped),
            )?;
        };
        let destination = mapped.pData.cast::<Instance>();
        for (index, sprite) in sprites.iter().enumerate() {
            let instance = Instance::pack(sprite, [scale_x, scale_y]);
            // SAFETY: The live mapping is aligned and holds capacity instances; index is in bounds.
            unsafe { destination.add(index).write(instance) };
        }
        // SAFETY: This subresource is still mapped and no CPU access follows.
        unsafe { context.Unmap(&self.buffer, 0) };
        u32::try_from(sprites.len()).map_err(|_| Error::from_hresult(E_INVALIDARG))
    }
}

fn next_capacity(current: usize, required: usize) -> usize {
    if required <= current {
        return current;
    }
    current.saturating_mul(2).min(MAX_CAPACITY).max(required)
}
