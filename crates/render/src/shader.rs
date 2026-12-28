use std::slice;

use windows::{
    Win32::{
        Foundation::E_FAIL,
        Graphics::Direct3D::{Fxc::D3DCompile, ID3DBlob, ID3DInclude},
    },
    core::{Error, PCSTR, Result, s},
};

static SOURCE: &[u8] = include_bytes!("sprite.hlsl");

pub fn vertex() -> Result<ID3DBlob> {
    compile(s!("vertex_main"), s!("vs_5_0"))
}

pub fn pixel() -> Result<ID3DBlob> {
    compile(s!("pixel_main"), s!("ps_5_0"))
}

fn compile(entry: PCSTR, profile: PCSTR) -> Result<ID3DBlob> {
    let mut shader = None;
    let mut diagnostics = None;
    // SAFETY: Source is static and sized, entry and profile are static C strings,
    // and both output slots are writable. No includes or defines are passed.
    let result = unsafe {
        D3DCompile(
            SOURCE.as_ptr().cast(),
            SOURCE.len(),
            s!("sprite.hlsl"),
            None,
            None::<&ID3DInclude>,
            entry,
            profile,
            0,
            0,
            &raw mut shader,
            Some(&raw mut diagnostics),
        )
    };
    result.map_err(|error| {
        if let Some(blob) = diagnostics.as_ref() {
            let text = String::from_utf8_lossy(bytes(blob));
            return Error::new(error.code(), text.trim_end_matches('\0'));
        }
        error
    })?;
    shader.ok_or_else(|| Error::from_hresult(E_FAIL))
}

pub fn bytes(blob: &ID3DBlob) -> &[u8] {
    // SAFETY: An owned blob keeps its initialized bytes alive for this borrow.
    let (ptr, len) = unsafe { (blob.GetBufferPointer(), blob.GetBufferSize()) };
    if len == 0 {
        return &[];
    }
    // SAFETY: A nonempty compiler blob supplies a non-null pointer to len bytes.
    unsafe { slice::from_raw_parts(ptr.cast(), len) }
}

#[test]
fn embedded_sprite_shaders_compile() -> Result<()> {
    let vertex_blob = vertex()?;
    let pixel_blob = pixel()?;
    assert!(!bytes(&vertex_blob).is_empty());
    assert!(!bytes(&pixel_blob).is_empty());
    Ok(())
}
