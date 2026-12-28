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
    retry_on_exit: bool,
}

impl PendingSave {
    /// Starts with a clean file and no scheduled work.
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            changed: None,
            retry_on_exit: false,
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
        if self.changed.take().is_some() || self.retry_on_exit {
            self.retry_on_exit = true;
            settings.save(&self.path)?;
            self.retry_on_exit = false;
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

#[test]
fn failure_stops_frame_retries_but_keeps_the_exit_write() -> Result<(), Error> {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("seasons-retry-{}", std::process::id()));
    fs::File::create_new(&dir)?;
    let path = dir.join("settings.toml");
    let mut timer = PendingSave::new(path.clone());
    let start = Instant::now();
    timer.changed(start);
    let settings = Settings::default();
    assert!(timer.poll(start + QUIET_TIME, &settings).is_err());
    fs::remove_file(&dir)?;
    timer.poll(start + QUIET_TIME * 2, &settings)?;
    assert!(!path.exists());
    timer.flush(&settings)?;
    assert!(matches!(crate::load(&path)?, crate::Loaded::Ready(_)));
    fs::remove_file(path)?;
    fs::remove_dir(dir)?;
    Ok(())
}
