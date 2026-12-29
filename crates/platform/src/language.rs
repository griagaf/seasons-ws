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

/// Shared tray and flyout captions in English and Russian.
pub mod labels {
    /// Localized text in English and Russian order.
    pub type Pair = [&'static str; 2];
    /// Master switch for all effects.
    pub const NAME: Pair = ["Desktop effects", "Эффекты рабочего стола"];
    /// Manual pause.
    pub const PAUSE: Pair = ["Pause", "Пауза"];
    /// End manual pause.
    pub const RESUME: Pair = ["Resume", "Продолжить"];
    /// Show flyout.
    pub const SETTINGS: Pair = ["Settings", "Настройки"];
    /// Quit application.
    pub const EXIT: Pair = ["Exit", "Выход"];
    /// First installed effect.
    pub const SNOW: Pair = ["Snow", "Снег"];
    /// Expand secondary settings.
    pub const MORE: Pair = ["Advanced settings  ›", "Дополнительно  ›"];
    /// Collapse secondary settings.
    pub const BACK_BASIC: Pair = ["‹  Effect settings", "‹  Настройки эффекта"];
    /// Return from display selection.
    pub const BACK_ADVANCED: Pair = ["‹  Advanced settings", "‹  Дополнительно"];
    /// Display selection page.
    pub const DISPLAYS: Pair = ["Displays  ›", "Экраны  ›"];
    /// Active effect heading.
    pub const EFFECT: Pair = ["Effect", "Эффект"];
    /// Cursor gusts.
    pub const WIND: Pair = ["Cursor wind", "Ветер от курсора"];
    /// Molding.
    pub const BALLS: Pair = ["Snowballs", "Снежки"];
    /// All connected screens.
    pub const ALL: Pair = ["All displays", "Все экраны"];
    /// One numbered display.
    pub const SCREEN: Pair = ["Display", "Экран"];
    /// Full-screen applications.
    pub const FULLSCREEN: Pair = ["Pause in full screen", "Пауза на полном экране"];
    /// Run at logon.
    pub const START: Pair = ["Start at sign-in", "Автозапуск"];
    /// Pause binding.
    pub const KEY: Pair = ["Pause shortcut", "Клавиша паузы"];
    /// No binding.
    pub const NONE: Pair = ["None", "Нет"];
    /// Clear a binding.
    pub const CLEAR: Pair = ["Clear shortcut", "Убрать сочетание"];
    /// Wait for a new chord.
    pub const RECORD: Pair = [
        "Press a shortcut, e.g. Ctrl+F9",
        "Нажмите сочетание, например Ctrl+F9",
    ];
    /// Reset action.
    pub const RESET: Pair = ["Reset", "Сбросить"];
    /// Confirm within the flyout.
    pub const CONFIRM: Pair = ["Restore defaults?", "Вернуть исходные настройки?"];
    /// Decline reset.
    pub const CANCEL: Pair = ["Cancel", "Отмена"];
    /// Failed system operation.
    pub const FAILURE: Pair = ["Could not change setting", "Не удалось изменить настройку"];
    /// Continue to the following display.
    pub const NEXT: Pair = ["Next display", "Следующий экран"];
}
