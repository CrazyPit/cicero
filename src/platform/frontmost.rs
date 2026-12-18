//! The application in front: which one it is, and bringing it back.

use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};

use super::PlatformError;

/// The number of a process.
pub(crate) type Pid = i32;

/// An application that runs.
#[derive(Debug, Clone)]
pub(crate) struct AppInfo {
    pub(crate) pid: Pid,
    /// Its name for people, or nothing when macOS does not tell it.
    pub(crate) name: String,
}

/// The application in front. There is none for a moment while the user switches.
pub(crate) fn current_app() -> Option<AppInfo> {
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    let name = app.localizedName().map(|name| name.to_string());
    Some(AppInfo {
        pid: app.processIdentifier(),
        name: name.unwrap_or_default(),
    })
}

/// Our own number. With our window in front, ⌘C would go to ourselves.
pub(crate) fn own_pid() -> Pid {
    NSRunningApplication::currentApplication().processIdentifier()
}

/// Brings an application to the front.
pub(crate) fn activate(pid: Pid) -> Result<(), PlatformError> {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid);
    let app = app.ok_or(PlatformError::AppGone)?;
    #[expect(
        deprecated,
        reason = "what replaces it needs macOS 14, and we run on 12"
    )]
    app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps);
    Ok(())
}
