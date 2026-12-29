//! Appearance sampled per opening. Explicit accessibility settings override decoration.
use super::HWND;
use windows::{
    Win32::{
        Graphics::Dwm::{
            DWMSBT_TRANSIENTWINDOW, DWMWA_BORDER_COLOR, DWMWA_SYSTEMBACKDROP_TYPE,
            DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
            DWMWINDOWATTRIBUTE, DwmExtendFrameIntoClientArea, DwmGetColorizationColor,
            DwmSetWindowAttribute,
        },
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            Controls::MARGINS,
            WindowsAndMessaging::{
                SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
            },
        },
    },
    core::{BOOL, w},
};

fn attribute(hwnd: HWND, key: DWMWINDOWATTRIBUTE, value: i32) -> bool {
    // SAFETY: Each requested attribute takes one four-byte integer, copied synchronously.
    unsafe { DwmSetWindowAttribute(hwnd, key, (&raw const value).cast(), 4).is_ok() }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Palette {
    pub(super) surface: u32,
    pub(super) ink: u32,
    pub(super) accent: u32,
    pub(super) contrast: bool,
    pub(super) glass: bool,
}

thread_local! {
    pub(super) static PALETTE: super::Cell<Palette> = super::Cell::default();
}

fn preferences() -> (bool, bool, u32) {
    let mut accessibility = HIGHCONTRASTW {
        cbSize: u32::try_from(size_of::<HIGHCONTRASTW>()).unwrap_or_default(),
        ..Default::default()
    };
    let mut light = 1u32;
    let mut bytes = 4;
    let mut color = 0u32;
    let mut opaque = BOOL::default();
    // SAFETY: The buffers are live, initialized and sized for the requested scalar settings.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            accessibility.cbSize,
            Some((&raw mut accessibility).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        );
        let _ = RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut light).cast()),
            Some(&raw mut bytes),
        );
        let _ = DwmGetColorizationColor(&raw mut color, &raw mut opaque);
    }
    let contrast = accessibility.dwFlags.contains(HCF_HIGHCONTRASTON);
    let dark = light == 0 && !contrast;
    let accent = (color.swap_bytes() >> 8) & 0x00ff_ffff;
    (dark, contrast, accent)
}

pub(super) fn configure(hwnd: HWND) {
    let (dark, contrast, accent) = preferences();
    attribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(dark));
    attribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0);
    attribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        if dark { 0x0050_5050 } else { 0x00d6_d6d6 },
    );
    let glass = !contrast && attribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW.0);
    let margins = MARGINS {
        cxLeftWidth: -1,
        ..Default::default()
    };
    // SAFETY: DWM reads the initialized full-client extension before returning.
    let glass = glass && unsafe { DwmExtendFrameIntoClientArea(hwnd, &raw const margins) }.is_ok();
    let (surface, ink) = if dark {
        (0x0020_2020, 0x00fa_fafa)
    } else {
        (0x00f8_f8f8, 0x0018_1818)
    };
    let accent = if accent == 0 { 0x00d4_7800 } else { accent };
    PALETTE.set(Palette {
        surface,
        ink,
        accent,
        contrast,
        glass,
    });
}

pub(super) fn background(hwnd: HWND) {
    use windows::Win32::{
        Foundation::COLORREF,
        Graphics::Gdi::{
            BeginPaint, COLOR_WINDOW, DC_BRUSH, EndPaint, FillRect, GetStockObject,
            GetSysColorBrush, HBRUSH, PAINTSTRUCT, SetDCBrushColor,
        },
    };
    let Palette {
        surface,
        contrast,
        glass,
        ..
    } = PALETTE.get();
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: Begin and end bracket a single WM_PAINT. Both brushes are borrowed.
    unsafe {
        let dc = BeginPaint(hwnd, &raw mut paint);
        let brush = if contrast {
            GetSysColorBrush(COLOR_WINDOW)
        } else {
            SetDCBrushColor(dc, COLORREF(if glass { 0 } else { surface }));
            HBRUSH(GetStockObject(DC_BRUSH).0)
        };
        FillRect(dc, &raw const paint.rcPaint, brush);
        let _ = EndPaint(hwnd, &raw const paint);
    }
}
