use windows::Win32::System::Console::{
    ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
};

/// Use an inherited pipe or file as-is. Only attach when the requested stream is missing.
#[must_use]
pub fn prepare_output(stderr: bool) -> bool {
    let stream = if stderr {
        STD_ERROR_HANDLE
    } else {
        STD_OUTPUT_HANDLE
    };
    // SAFETY: Both constants identify standard process streams. The handle is borrowed.
    let available = || unsafe { GetStdHandle(stream) }.is_ok_and(|handle| !handle.is_invalid());
    if available() {
        return true;
    }
    // SAFETY: Called by the main thread at exit with the documented parent PID sentinel.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_ok() && available()
}

/// Displays a startup failure when a diagnostic stream is unavailable.
pub fn show_error(message: &str) {
    use windows::{
        Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
        core::{HSTRING, w},
    };
    let text = HSTRING::from(message);
    // SAFETY: Both strings are terminated and live until the synchronous dialog returns.
    let _ = unsafe { MessageBoxW(None, &text, w!("Seasons"), MB_ICONERROR) };
}
