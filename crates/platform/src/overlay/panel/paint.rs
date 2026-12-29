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
    if kind == 0 && !PALETTE.get().3 {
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
        if kind == 0 {
            flags |= DT_CENTER;
        }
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
