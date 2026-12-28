#![warn(missing_docs)]
#![forbid(unsafe_code)]

//! User preferences for the Seasons host, independent of Windows and rendering.
//!
//! ```
//! let settings = seasons_settings::Settings::default();
//! assert!(settings.enabled);
//! ```

use serde::{Deserialize, Serialize};

/// Desktop preferences in the versioned settings file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
// Each switch is independent and maps directly to one TOML key.
#[allow(clippy::struct_excessive_bools)]
#[serde(default)]
pub struct Settings {
    /// Whether to animate the selected effect.
    pub enabled: bool,
    /// Stable effect key.
    pub effect: String,
    /// Enable cursor gusts and sweeping.
    pub cursor_wind: bool,
    /// Enable molding and throwing with Shift.
    pub snowballs: bool,
    /// Selected display numbers in desktop order (one-based). Empty selects all.
    pub screens: Vec<u32>,
    /// Suspend during full-screen applications.
    pub pause_fullscreen: bool,
    /// Request startup at sign-in.
    pub autostart: bool,
    /// Pause shortcut in modifier+key notation. Empty disables it.
    pub pause_hotkey: String,
    /// Enable the emergency exit shortcut in release builds.
    pub emergency_exit: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            effect: "snow".into(),
            cursor_wind: true,
            snowballs: true,
            screens: Vec::new(),
            pause_fullscreen: true,
            autostart: false,
            pause_hotkey: String::new(),
            emergency_exit: true,
        }
    }
}
