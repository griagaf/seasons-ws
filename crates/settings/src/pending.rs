//! Coalescing timer owned by the application message loop.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use super::{Error, Settings};

const QUIET_TIME: Duration = Duration::from_millis(400);

/// One pending write per preferences file. The caller supplies the latest state at flush.
pub struct PendingSave {
    path: PathBuf,
    changed: Option<Instant>,
}

impl PendingSave {
    /// Starts with a clean file and no scheduled work.
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            changed: None,
        }
    }

    /// Restarts the quiet period after an edit, without disk access.
    pub fn changed(&mut self, now: Instant) {
        self.changed = Some(now);
    }

    /// Writes once after 400 ms without edits. On failure, retries on the next edit or exit.
    ///
    /// # Errors
    /// Propagates [`Settings::save`] errors.
    pub fn poll(&mut self, now: Instant, settings: &Settings) -> Result<(), Error> {
        if self
            .changed
            .is_some_and(|last| now.saturating_duration_since(last) >= QUIET_TIME)
        {
            self.flush(settings)?;
        }
        Ok(())
    }

    /// Saves any outstanding edit immediately on orderly shutdown.
    ///
    /// # Errors
    /// Propagates [`Settings::save`] errors.
    pub fn flush(&mut self, settings: &Settings) -> Result<(), Error> {
        if self.changed.take().is_some() {
            settings.save(&self.path)?;
        }
        Ok(())
    }
}

#[test]
fn burst_writes_latest_once_and_exit_drains_pending() -> Result<(), Error> {
    use std::fs;
    let path = std::env::temp_dir().join(format!("seasons-timer-{}.toml", std::process::id()));
    let mut timer = PendingSave::new(path.clone());
    let mut value = Settings::default();
    let start = Instant::now();
    timer.changed(start);
    let last = start + QUIET_TIME / 2;
    value.enabled = false;
    timer.changed(last);
    timer.poll(start + QUIET_TIME, &value)?;
    assert!(!path.exists());
    timer.poll(last + QUIET_TIME, &value)?;
    value.enabled = true;
    timer.poll(last + QUIET_TIME * 2, &value)?;
    assert!(!Settings::parse(&fs::read_to_string(&path)?)?.enabled);
    timer.changed(last + QUIET_TIME * 2);
    timer.flush(&value)?;
    assert!(Settings::parse(&fs::read_to_string(&path)?)?.enabled);
    fs::remove_file(path)?;
    Ok(())
}
