//! Override paint only. Native controls keep focus, capture and accessible roles.
use super::{HWND, LPARAM, LRESULT, WPARAM, theme::PALETTE};
use windows::Win32::{
    Foundation::{COLORREF, RECT},
    Graphics::Gdi::{
        BeginPaint, DC_BRUSH, DT_CENTER, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, DrawFocusRect,
        DrawTextW, EndPaint, FillRect, GetStockObject, HBRUSH, HGDIOBJ, PAINTSTRUCT, SelectObject,
        SetBkMode, SetDCBrushColor, SetTextColor, TRANSPARENT,
    },
    UI::{
        Input::KeyboardAndMouse::GetFocus,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{GetClientRect, GetWindowTextW, SendMessageW, WM_GETFONT, WM_PAINT},
    },
};

pub(super) fn install(hwnd: HWND, kind: usize) {
    if !PALETTE.get().3 {
        // SAFETY: The callback is static, data is scalar and native teardown removes the subclass.
        unsafe {
            let _ = SetWindowSubclass(hwnd, Some(child), 1, kind);
        }
    }
}

unsafe extern "system" fn child(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    kind: usize,
) -> LRESULT {
    if msg == WM_PAINT {
        draw(hwnd, kind);
        return LRESULT(0);
    }
    // SAFETY: Original arguments are forwarded on the subclass thread.
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

fn draw(hwnd: HWND, kind: usize) {
    let mut paint = PAINTSTRUCT::default();
    let mut bounds = RECT::default();
    let (surface, ink, _, _, _) = PALETTE.get();
    // SAFETY: Paint DC and window belong to this dispatch. Stock objects are borrowed.
    unsafe {
        let dc = BeginPaint(hwnd, &raw mut paint);
        let _ = GetClientRect(hwnd, &raw mut bounds);
        SetDCBrushColor(dc, COLORREF(surface));
        FillRect(dc, &raw const bounds, HBRUSH(GetStockObject(DC_BRUSH).0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(ink));
        let font = SendMessageW(hwnd, WM_GETFONT, None, None);
        let old = SelectObject(
            dc,
            HGDIOBJ(std::ptr::with_exposed_provenance_mut(
                font.0.cast_unsigned(),
            )),
        );
        let mut title = [0u16; 256];
        let count = GetWindowTextW(hwnd, &mut title);
        let mut text = bounds;
        let mut flags = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;
        if kind == 1 {
            text.right -= bounds.bottom * 2;
        } else {
            flags |= DT_CENTER;
        }
        decorate(hwnd, dc, bounds, kind);
        DrawTextW(
            dc,
            &mut title[..usize::try_from(count).unwrap_or_default().min(255)],
            &raw mut text,
            flags,
        );
        if GetFocus() == hwnd {
            let _ = DrawFocusRect(dc, &raw const bounds);
        }
        SelectObject(dc, old);
        let _ = EndPaint(hwnd, &raw const paint);
    }
}

fn decorate(hwnd: HWND, dc: windows::Win32::Graphics::Gdi::HDC, rect: RECT, kind: usize) {
    use windows::Win32::{
        Graphics::Gdi::{DC_PEN, RoundRect, SetDCPenColor},
        UI::WindowsAndMessaging::BM_GETCHECK,
    };
    let (surface, ink, accent, _, _) = PALETTE.get();
    let height = rect.bottom;
    let unit = (height / 8).max(1);
    let right = rect.right - unit;
    let left = right - 10 * unit;
    let middle = height / 2;
    let color = if accent == 0 { 0x00d4_7800 } else { accent };
    // SAFETY: All GDI objects are stock objects selected into this temporary paint DC.
    unsafe {
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(DC_PEN));
        if kind != 1 {
            let edge = if kind == 2 { color } else { 0x0088_8888 };
            SetDCPenColor(dc, COLORREF(edge));
            let _ = RoundRect(dc, 0, 0, rect.right, height, unit * 3, unit * 3);
            return;
        }
        let on = SendMessageW(hwnd, BM_GETCHECK, None, None).0 == 1;
        SetDCBrushColor(dc, COLORREF(if on { color } else { surface }));
        SetDCPenColor(dc, COLORREF(if on { color } else { ink }));
        let _ = RoundRect(
            dc,
            left,
            middle - 3 * unit,
            right,
            middle + 3 * unit,
            6 * unit,
            6 * unit,
        );
        let x = if on {
            right - 3 * unit
        } else {
            left + 3 * unit
        };
        let thumb = if on { contrast(color) } else { ink };
        SetDCBrushColor(dc, COLORREF(thumb));
        SetDCPenColor(dc, COLORREF(thumb));
        let _ = RoundRect(
            dc,
            x - 2 * unit,
            middle - 2 * unit,
            x + 2 * unit,
            middle + 2 * unit,
            4 * unit,
            4 * unit,
        );
    }
}

fn contrast(bgr: u32) -> u32 {
    let [red, green, blue, _] = bgr.to_le_bytes();
    if u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114 >= 140_000 {
        0
    } else {
        0x00ff_ffff
    }
}
