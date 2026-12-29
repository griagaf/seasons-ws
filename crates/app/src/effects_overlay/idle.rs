//! Continue applying settings while rendering is suspended.
use super::{DEVICE_RETRY, Duration, Instant, RunError, ScreenGroup, SessionEnd};
pub(super) fn disabled(
    preferences: &mut crate::preferences::Preferences,
) -> Result<SessionEnd, RunError> {
    const IDLE_INTERVAL: Duration = Duration::from_millis(500);
    loop {
        preferences.poll(Instant::now());
        if preferences.rebuild {
            return Ok(SessionEnd::DisplaysChanged);
        }
        if let Some(end) = seasons_platform::wait(IDLE_INTERVAL)? {
            return Ok(end);
        }
    }
}

pub(super) fn paused(
    preferences: &mut crate::preferences::Preferences,
    group: &mut ScreenGroup<'_>,
) -> Result<Option<SessionEnd>, RunError> {
    while seasons_platform::paused(preferences.values.pause_fullscreen) {
        group.controls(preferences, Instant::now());
        if preferences.rebuild {
            return Ok(Some(SessionEnd::DisplaysChanged));
        }
        if let Some(end) = seasons_platform::wait(DEVICE_RETRY)? {
            return Ok(Some(end));
        }
    }
    Ok(None)
}
