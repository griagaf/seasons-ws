//! Native slider geometry with a system-colored fill and keyboard thumb.
use super::{
    HWND, LPARAM,
    theme::{PALETTE, Palette},
};
use windows::Win32::{
    Foundation::{COLORREF, RECT},
    Graphics::Gdi::{DC_BRUSH, GetStockObject, SelectObject, SetDCBrushColor},
    UI::WindowsAndMessaging::SendMessageW,
};
pub(super) fn draw(hwnd: HWND, dc: windows::Win32::Graphics::Gdi::HDC, rect: RECT) {
    use windows::Win32::{
        Graphics::Gdi::{DC_PEN, RoundRect, SetDCPenColor},
        UI::Controls::TBM_GETTHUMBRECT,
    };
    let Palette {
        surface,
        ink,
        accent,
        ..
    } = PALETTE.get();
    let mut thumb = RECT::default();
    let mid = rect.bottom / 2;
    let unit = (rect.bottom / 12).max(1);
    // SAFETY: The native trackbar writes one RECT. All drawing uses the temporary paint DC.
    unsafe {
        SendMessageW(
            hwnd,
            TBM_GETTHUMBRECT,
            None,
            Some(LPARAM(&raw mut thumb as isize)),
        );
        let x = thumb.left.midpoint(thumb.right);
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(DC_PEN));
        for (start, end, color) in [
            (4 * unit, x, accent),
            (x, rect.right - 4 * unit, 0x0080_8080),
        ] {
            SetDCBrushColor(dc, COLORREF(color));
            SetDCPenColor(dc, COLORREF(color));
            let _ = RoundRect(dc, start, mid - unit, end, mid + unit, 2 * unit, 2 * unit);
        }
        for (r, fill, edge) in [(5 * unit, surface, ink), (3 * unit, accent, accent)] {
            SetDCBrushColor(dc, COLORREF(fill));
            SetDCPenColor(dc, COLORREF(edge));
            let _ = RoundRect(dc, x - r, mid - r, x + r, mid + r, 2 * r, 2 * r);
        }
    }
}
