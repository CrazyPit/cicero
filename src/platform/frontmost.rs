//! Tracking and activating macOS applications.
//!
//! Built directly on `NSWorkspace` and `NSRunningApplication` via `objc2`.
//! The two operations Cicero needs are:
//!
//! - [`current_pid`] — read the PID of the application that is frontmost
//!   right now, so we can return focus to it after the user finishes
//!   editing.
//! - [`activate`] — bring an application back to the foreground by PID, in
//!   preparation for a synthetic ⌘+V.

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};

use super::PlatformError;

/// A POSIX process identifier.
pub type Pid = i32;

/// Minimal identification of a running macOS application.
#[derive(Debug, Clone)]
pub struct AppInfo {
    /// POSIX process identifier.
    pub pid: Pid,
    /// Localised display name (e.g. "Slack", "Notion"), or empty if `AppKit`
    /// could not provide one.
    pub name: String,
}

/// Snapshot of the application currently in the foreground.
///
/// Returns `None` if `AppKit` reports no frontmost application — for example
/// during early boot or after the user has dismissed every window. Callers
/// should treat `None` as "give up gracefully", not as an error.
#[must_use]
pub fn current_app() -> Option<AppInfo> {
    autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        let app = workspace.frontmostApplication()?;
        let pid = app.processIdentifier();
        let name = app
            .localizedName()
            .map(|s| s.to_string())
            .unwrap_or_default();
        Some(AppInfo { pid, name })
    })
}

/// PID of the currently frontmost macOS application, if any.
///
/// Convenience wrapper around [`current_app`] for callers that only need
/// the PID.
#[must_use]
pub fn current_pid() -> Option<Pid> {
    current_app().map(|a| a.pid)
}

/// Bring the application with the given `pid` to the foreground.
///
/// Uses `NSRunningApplication.activateWithOptions` with
/// `activateIgnoringOtherApps` so the activation succeeds even if our own
/// window is currently key.
///
/// # Errors
/// Returns [`PlatformError::AppNotFound`] if no running application matches
/// `pid` — most likely because the source application exited between
/// selection capture and paste-back.
pub fn activate(pid: Pid) -> Result<(), PlatformError> {
    autoreleasepool(|_| {
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
            .ok_or(PlatformError::AppNotFound(pid))?;
        // `ActivateIgnoringOtherApps` is deprecated in macOS 14 but still
        // works; the replacement `activate(...)` is macOS-14-only and we
        // target 12+.
        #[allow(deprecated)]
        app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
        Ok(())
    })
}
