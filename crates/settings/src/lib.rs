#![warn(missing_docs)]
#![forbid(unsafe_code)]

//! User preferences for the Seasons host, independent of Windows and rendering.
//!
//! ```
//! let settings = seasons_settings::Settings::default();
//! assert!(settings.enabled);
//! ```

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    /// Integer controls keyed by effect and parameter identifiers.
    pub parameters: BTreeMap<String, BTreeMap<String, i64>>,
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
            parameters: BTreeMap::new(),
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

mod pending;
pub use pending::PendingSave;
mod storage;
pub use storage::{Loaded, load};
mod validation;

const VERSION: i64 = 1;

/// Failure to decode a versioned preferences file.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Settings could not be read, backed up or replaced.
    #[error("settings I/O: {0}")]
    Io(#[from] std::io::Error),
    /// Settings exceeded the file size budget.
    #[error("settings exceed 256 KiB")]
    TooLarge,
    /// Malformed document or incompatible field type.
    #[error("invalid settings TOML")]
    Invalid,
    /// Another format needs its own reader and must be preserved.
    #[error("unsupported settings version {0}")]
    Version(i64),
    /// Settings could not be represented in TOML.
    #[error("cannot encode settings")]
    Encode(#[from] toml::ser::Error),
}

impl Settings {
    /// Reads and normalizes a versioned TOML document, ignoring unknown fields.
    ///
    /// # Errors
    /// Returns [`Error::Invalid`] for missing versions or invalid data and
    /// [`Error::Version`] for unsupported formats.
    pub fn parse(source: &str) -> Result<Self, Error> {
        let mut table: toml::Table = toml::from_str(source).map_err(|_| Error::Invalid)?;
        match table.get("version").and_then(toml::Value::as_integer) {
            Some(VERSION) => {
                validation::filter_extensions(&mut table);
                let mut settings: Self = table.try_into().map_err(|_| Error::Invalid)?;
                settings.normalize();
                Ok(settings)
            }
            Some(other) => Err(Error::Version(other)),
            None => Err(Error::Invalid),
        }
    }

    /// Encodes all preferences with the current format version.
    ///
    /// # Errors
    /// Returns [`Error::Encode`] if serialization fails.
    pub fn encode(&self) -> Result<String, Error> {
        let mut table = toml::Table::try_from(self)?;
        table.insert("version".into(), VERSION.into());
        Ok(toml::to_string_pretty(&table)?)
    }
}

#[test]
fn format_requires_version_and_accepts_extensions() -> Result<(), Error> {
    assert!(matches!(Settings::parse(""), Err(Error::Invalid)));
    assert!(matches!(
        Settings::parse("version=2\nenabled=1"),
        Err(Error::Version(2))
    ));
    let settings = Settings::parse("version=1\nextra=true\n[parameters.snow]\ncount=200")?;
    assert_eq!(settings.parameters["snow"]["count"], 200);
    assert_eq!(Settings::parse(&settings.encode()?)?, settings);
    Ok(())
}
