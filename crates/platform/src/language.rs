//! User interface language selection for the tray and flyout.

/// Select Russian for all Russian UI sublanguages, English otherwise.
#[must_use]
pub fn russian() -> bool {
    // SAFETY: Reads the user UI language without any pointers.
    primary_is_russian(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
}

fn primary_is_russian(language: u16) -> bool {
    const PRIMARY_MASK: u16 = 0x03ff;
    const RUSSIAN: u16 = 0x19;
    language & PRIMARY_MASK == RUSSIAN
}

#[test]
fn language_ignores_region_and_falls_back_to_english() {
    assert!(primary_is_russian(0x0419));
    assert!(primary_is_russian(0x0819));
    assert!(!primary_is_russian(0x0409));
    assert!(!primary_is_russian(0));
}
