//! Same-directory replacement for a single writer.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

use super::{Error, Settings};

const MAX_BYTES: u64 = 256 * 1024;

impl Settings {
    /// Writes a validated snapshot through an exclusive sibling temporary file.
    ///
    /// # Errors
    /// Returns an encoding, size or filesystem error. The previous file is replaced
    /// only after the new contents have reached the filesystem.
    pub fn save(&self, path: &Path) -> Result<(), Error> {
        let mut snapshot = self.clone();
        snapshot.normalize();
        let data = snapshot.encode()?;
        if data.len() as u64 > MAX_BYTES {
            return Err(Error::TooLarge);
        }
        let directory = path
            .parent()
            .ok_or_else(|| io::Error::other("missing parent"))?;
        fs::create_dir_all(directory)?;
        let mut name = path.as_os_str().to_owned();
        name.push(format!(".{}.tmp", std::process::id()));
        let temp = Path::new(&name);
        let file = File::create_new(temp)?;
        let result = write_snapshot(file, data.as_bytes()).and_then(|()| fs::rename(temp, path));
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        Ok(result?)
    }
}

fn write_snapshot(mut file: File, data: &[u8]) -> io::Result<()> {
    file.write_all(data)?;
    file.sync_all()
}

#[test]
fn replacement_preserves_old_contents_on_failure() -> Result<(), Error> {
    let dir = std::env::temp_dir().join(format!("seasons-save-{}", std::process::id()));
    let path = dir.join("настройки.toml");
    let mut settings = Settings::default();
    settings.save(&path)?;
    settings.enabled = false;
    settings.save(&path)?;
    let saved = fs::read_to_string(&path)?;
    assert!(!Settings::parse(&saved)?.enabled);
    let temp = path.with_extension(format!("toml.{}.tmp", std::process::id()));
    File::create_new(&temp)?;
    assert!(settings.save(&path).is_err());
    assert_eq!(fs::read_to_string(&path)?, saved);
    fs::remove_file(temp)?;
    fs::remove_file(path)?;
    fs::remove_dir(dir)?;
    Ok(())
}
