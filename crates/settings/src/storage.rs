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

/// Startup action for a successfully read preferences path.
#[derive(Debug)]
pub enum Loaded {
    /// Validated user preferences.
    Ready(Settings),
    /// First launch, schedule a default file.
    Missing,
    /// Invalid contents were backed up, schedule defaults and log the incident.
    Recovered(std::path::PathBuf),
}

/// Reads a bounded document and backs up corrupt bytes, including invalid UTF-8.
///
/// # Errors
/// Returns an error for inaccessible files, unsupported versions, excessive size or
/// backup failures. Callers must suspend writes on error.
pub fn load(path: &Path) -> Result<Loaded, Error> {
    use std::io::Read;
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Loaded::Missing),
        Err(e) => return Err(e.into()),
    };
    let mut data = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let source = str::from_utf8(&data).map_err(|_| Error::Invalid);
    match source.and_then(Settings::parse) {
        Ok(mut settings) => {
            settings.normalize();
            Ok(Loaded::Ready(settings))
        }
        Err(Error::Invalid) => backup(path, &data),
        Err(error) => Err(error),
    }
}

fn backup(path: &Path, data: &[u8]) -> Result<Loaded, Error> {
    const BACKUP_SLOTS: usize = 32;
    for index in 0..BACKUP_SLOTS {
        let mut name = path.as_os_str().to_owned();
        if index != 0 {
            name.push(format!(".{index}"));
        }
        name.push(".bad");
        let copy = Path::new(&name);
        match File::create_new(copy) {
            Ok(file) => {
                write_snapshot(file, data)?;
                return Ok(Loaded::Recovered(copy.to_owned()));
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(io::Error::other("settings backup slots exhausted").into())
}

#[test]
fn corruption_keeps_previous_backups_and_future_versions() -> Result<(), Error> {
    let dir = std::env::temp_dir().join(format!("seasons-read-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let path = dir.join("settings.toml");
    assert!(matches!(load(&path)?, Loaded::Missing));
    for bytes in [b"version=1\nenabled=42".as_slice(), &[255]] {
        fs::write(&path, bytes)?;
        let Loaded::Recovered(copy) = load(&path)? else {
            panic!("backup required")
        };
        assert_eq!(fs::read(copy)?, bytes);
    }
    assert_eq!(
        fs::read(dir.join("settings.toml.bad"))?,
        b"version=1\nenabled=42"
    );
    fs::write(&path, "version=3")?;
    assert!(matches!(load(&path), Err(Error::Version(3))));
    assert_eq!(fs::read(&path)?, b"version=3");
    fs::remove_dir_all(dir)?;
    Ok(())
}
