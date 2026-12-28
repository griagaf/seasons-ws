//! Current-user startup command for the installed executable.
use std::{io, os::windows::ffi::OsStrExt, path::Path};
use windows::{
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW},
    },
    core::w,
};

const RUN: windows::core::PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: windows::core::PCWSTR = w!("Seasons");

/// Synchronizes only the Seasons value under the current user's Run key.
///
/// # Errors
/// Returns path, command length or registry errors.
pub fn set_autostart(enabled: bool) -> io::Result<()> {
    update(enabled)?;
    crate::overlay::startup(enabled);
    Ok(())
}

fn update(enabled: bool) -> io::Result<()> {
    if !enabled {
        // SAFETY: Both strings are static. Only the named value is removed.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        return status.ok().map_err(io::Error::other);
    }
    let bytes = command(&std::env::current_exe()?)?;
    let size = u32::try_from(bytes.len()).map_err(io::Error::other)?;
    // SAFETY: The quoted UTF-16 command includes its NUL and lives through the call.
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            REG_SZ.0,
            Some(bytes.as_ptr().cast()),
            size,
        )
    }
    .ok()
    .map_err(io::Error::other)
}

fn command(path: &Path) -> io::Result<Vec<u8>> {
    const RUN_LIMIT: usize = 260;
    let quote = u16::from(b'"');
    let text = std::iter::once(quote)
        .chain(path.as_os_str().encode_wide())
        .chain([quote, 0]);
    let bytes: Vec<_> = text.flat_map(u16::to_le_bytes).collect();
    if bytes.len() > RUN_LIMIT * size_of::<u16>() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Run command exceeds 260 UTF-16 units",
        ));
    }
    Ok(bytes)
}

#[test]
fn command_quotes_unicode_and_counts_terminator() -> io::Result<()> {
    let path = Path::new(r"C:\Снег и лёд\seasons.exe");
    let expected: Vec<_> = format!("\"{}\"\0", path.display())
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    assert_eq!(command(path)?, expected);
    assert!(command(Path::new(&"🌨".repeat(129))).is_err());
    Ok(())
}
