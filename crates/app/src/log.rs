//! Small, bounded startup diagnostics outside the roaming profile.

use std::{
    env,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

const MAX_LOG_BYTES: u64 = 64 * 1024;
const MAX_MESSAGE_BYTES: usize = 2048;

pub(crate) fn directory(variable: &str) -> io::Result<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|root| root.is_absolute())
        .map(|root| root.join("Seasons"))
        .ok_or_else(|| io::Error::other(format!("Missing or relative {variable}")))
}

pub(crate) fn record(message: &str) -> io::Result<()> {
    append(&directory("LOCALAPPDATA")?, message)
}

fn append(dir: &Path, message: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let path = dir.join("startup.log");
    let mut entry =
        message[..message.floor_char_boundary(MAX_MESSAGE_BYTES)].replace(['\r', '\n'], " ");
    entry.push('\n');
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    if file.metadata()?.len().saturating_add(entry.len() as u64) > MAX_LOG_BYTES {
        drop(file);
        fs::rename(&path, dir.join("startup.log.1"))?;
        file = fs::File::create_new(path)?;
    }
    file.write_all(entry.as_bytes())
}

#[test]
fn rotations_bound_both_files_and_keep_whole_code_points() -> io::Result<()> {
    let dir = env::temp_dir().join(format!("seasons-log-{}", std::process::id()));
    let line = "x".to_owned() + &"я".repeat(MAX_MESSAGE_BYTES);
    for _ in 0..70 {
        append(&dir, &line)?;
    }
    for name in ["startup.log", "startup.log.1"] {
        let data = fs::read_to_string(dir.join(name))?;
        assert!(data.ends_with('\n'));
        assert!(data.len() as u64 <= MAX_LOG_BYTES);
    }
    fs::remove_dir_all(dir)
}
