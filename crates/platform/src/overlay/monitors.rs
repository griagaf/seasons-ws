use windows::{
    Win32::{
        Foundation::{E_FAIL, LPARAM, RECT},
        Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR},
    },
    core::{BOOL, Error},
};

use super::OverlayError;

pub(super) fn enumerate() -> Result<Vec<RECT>, OverlayError> {
    let mut bounds = Vec::<RECT>::new();
    let data = LPARAM(&mut bounds as *mut _ as isize);
    // SAFETY: Enumeration is synchronous and the vector lives until the final callback.
    if !unsafe { EnumDisplayMonitors(None, None, Some(collect), data) }.as_bool()
        || bounds.is_empty()
    {
        return Err(unavailable());
    }
    bounds.sort_unstable_by_key(|r| (r.left, r.top, r.right, r.bottom));
    bounds.dedup();
    Ok(bounds)
}

fn unavailable() -> OverlayError {
    OverlayError {
        operation: "EnumDisplayMonitors",
        source: Error::from_hresult(E_FAIL),
    }
}

unsafe extern "system" fn collect(_: HMONITOR, _: HDC, rect: *mut RECT, data: LPARAM) -> BOOL {
    // SAFETY: Windows supplies a monitor rectangle and enumerate exclusively lends the vector.
    let (bounds, rect) = unsafe { (&mut *(data.0 as *mut Vec<RECT>), *rect) };
    if rect.left < rect.right && rect.top < rect.bottom {
        bounds.push(rect);
    }
    true.into()
}

#[cfg(test)]
mod tests {
    #[test]
    fn enumeration_returns_unique_nonempty_screens_with_primary() {
        let bounds = super::enumerate().expect("Windows desktop");
        assert!(bounds.iter().any(|r| r.left == 0 && r.top == 0));
        assert!(bounds.iter().all(|r| r.left < r.right && r.top < r.bottom));
        assert!(bounds.windows(2).all(|pair| pair[0] != pair[1]));
    }
}
