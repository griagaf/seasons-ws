//! Override paint only. Native controls keep focus, capture and accessible roles.
use super::{
    HWND, LPARAM, LRESULT, WPARAM,
    theme::{PALETTE, Palette},
};
use windows::Win32::{
    Foundation::{COLORREF, RECT},
    Graphics::Gdi::{
        BeginPaint, DC_BRUSH, DT_CENTER, DT_END_ELLIPSIS, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
        DrawFocusRect, DrawTextW, EndPaint, FillRect, GetStockObject, HBRUSH, HGDIOBJ, PAINTSTRUCT,
        SelectObject, SetBkMode, SetDCBrushColor, SetTextColor, TRANSPARENT,
    },
    UI::{
        Input::KeyboardAndMouse::GetFocus,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            BM_SETCHECK, BM_SETSTATE, GetClientRect, GetWindowTextW, SendMessageW, UISF_HIDEFOCUS,
            WM_ERASEBKGND, WM_GETFONT, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP,
            WM_PAINT, WM_QUERYUISTATE, WM_SETFOCUS, WM_SETTEXT, WM_UPDATEUISTATE,
        },
    },
};

#[repr(usize)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Action,
    Switch,
    Caption,
    Readout,
    Rail,
}

pub(super) fn install(hwnd: HWND, kind: Part) {
    if !PALETTE.get().contrast {
        // SAFETY: The callback is static, data is scalar and native teardown removes the subclass.
        unsafe {
            let _ = SetWindowSubclass(hwnd, Some(child), 1, kind as usize);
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
    if msg == WM_ERASEBKGND {
        return LRESULT(1);
    }
    if msg == WM_PAINT && !PALETTE.get().contrast {
        let Some(&part) = [
            Part::Action,
            Part::Switch,
            Part::Caption,
            Part::Readout,
            Part::Rail,
        ]
        .get(kind) else {
            // SAFETY: An unknown subclass tag leaves the original message untouched.
            return unsafe { DefSubclassProc(hwnd, msg, w, l) };
        };
        draw(hwnd, part);
        return LRESULT(0);
    }
    // SAFETY: Original arguments are forwarded on the subclass thread.
    let result = unsafe { DefSubclassProc(hwnd, msg, w, l) };

    if matches!(
        msg,
        WM_SETFOCUS
            | WM_KILLFOCUS
            | WM_LBUTTONDOWN
            | WM_LBUTTONUP
            | WM_KEYUP
            | WM_UPDATEUISTATE
            | WM_SETTEXT
            | BM_SETCHECK
            | BM_SETSTATE
    ) {
        // SAFETY: Repaint is scheduled without a borrowed update rectangle.
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
        }
    }
    result
}

fn draw(hwnd: HWND, kind: Part) {
    let mut paint = PAINTSTRUCT::default();
    let mut bounds = RECT::default();
    let Palette { surface, ink, .. } = PALETTE.get();
    // SAFETY: Paint DC and window belong to this dispatch. Stock objects are borrowed.
    unsafe {
        let dc = BeginPaint(hwnd, &raw mut paint);
        let _ = GetClientRect(hwnd, &raw mut bounds);
        SetDCBrushColor(dc, COLORREF(surface));
        FillRect(dc, &raw const bounds, HBRUSH(GetStockObject(DC_BRUSH).0));
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(ink));
        if kind == Part::Rail {
            super::rail::draw(hwnd, dc, bounds);
        }
        let font = SendMessageW(hwnd, WM_GETFONT, None, None);
        let old = SelectObject(
            dc,
            HGDIOBJ(std::ptr::with_exposed_provenance_mut(
                font.0.cast_unsigned(),
            )),
        );
        if kind != Part::Rail {
            caption(hwnd, dc, bounds, kind);
        }
        if GetFocus() == hwnd
            && SendMessageW(hwnd, WM_QUERYUISTATE, None, None)
                .0
                .cast_unsigned()
                & UISF_HIDEFOCUS as usize
                == 0
        {
            let inset = (bounds.bottom / 16).max(1);
            bounds.left += inset;
            bounds.top += inset;
            bounds.right -= inset;
            bounds.bottom -= inset;
            let _ = DrawFocusRect(dc, &raw const bounds);
        }
        SelectObject(dc, old);
        let _ = EndPaint(hwnd, &raw const paint);
    }
}
fn caption(hwnd: HWND, dc: windows::Win32::Graphics::Gdi::HDC, bounds: RECT, kind: Part) {
    // SAFETY: Caption reads use a bounded UTF-16 buffer. Dispatch owns the paint DC.
    unsafe {
        let mut title = [0u16; 256];
        let count = GetWindowTextW(hwnd, &mut title);
        let mut text = bounds;
        let mut flags = DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS;
        match kind {
            Part::Switch => {
                text.left += bounds.bottom / 6;
                text.right -= bounds.bottom * 2;
            }
            Part::Caption => {}
            Part::Readout => flags |= DT_RIGHT,
            _ => flags |= DT_CENTER,
        }
        if matches!(kind, Part::Switch | Part::Action) {
            decorate(hwnd, dc, bounds, kind);
        }
        DrawTextW(
            dc,
            &mut title[..usize::try_from(count).unwrap_or_default().min(255)],
            &raw mut text,
            flags,
        );
    }
}

fn decorate(hwnd: HWND, dc: windows::Win32::Graphics::Gdi::HDC, rect: RECT, kind: Part) {
    use windows::Win32::{
        Graphics::Gdi::{DC_PEN, RoundRect, SetDCPenColor},
        UI::WindowsAndMessaging::{BM_GETCHECK, BM_GETSTATE, BST_PUSHED},
    };
    let Palette {
        surface,
        ink,
        accent: color,
        ..
    } = PALETTE.get();
    let height = rect.bottom;
    let unit = (height / 9).max(1);
    let right = rect.right - unit;
    let left = right - 10 * unit;
    let middle = height / 2;
    // SAFETY: All GDI objects are stock objects selected into this temporary paint DC.
    unsafe {
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(DC_PEN));
        if kind != Part::Switch {
            let (idle, pressed, edge) = if surface < 0x0080_8080 {
                (0x0030_3030, 0x0042_4242, 0x0048_4848)
            } else {
                (0x00ff_ffff, 0x00ea_eaea, 0x00db_dbdb)
            };
            let state = SendMessageW(hwnd, BM_GETSTATE, None, None);
            let fill = if state.0.cast_unsigned() & BST_PUSHED as usize == 0 {
                idle
            } else {
                pressed
            };
            SetDCBrushColor(dc, COLORREF(fill));
            SetDCPenColor(dc, COLORREF(edge));
            let _ = RoundRect(dc, 0, 0, rect.right, height, unit * 3, unit * 3);
            return;
        }
        let on = SendMessageW(hwnd, BM_GETCHECK, None, None).0 == 1;
        SetDCBrushColor(dc, COLORREF(if on { color } else { surface }));
        SetDCPenColor(dc, COLORREF(if on { color } else { ink }));
        thumb(dc, [left, right, middle, unit], on);
    }
}

fn thumb(dc: windows::Win32::Graphics::Gdi::HDC, geometry: [i32; 4], on: bool) {
    use windows::Win32::Graphics::Gdi::{RoundRect, SetDCPenColor};
    let [left, right, middle, unit] = geometry;
    let Palette {
        accent: color, ink, ..
    } = PALETTE.get();
    // SAFETY: The parent paint operation has selected both stock objects.
    unsafe {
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
