//! Pasting transformed text back into the source application.
//!
//! Mirror image of [`crate::platform::capture`]. After the user submits the
//! edited text, we must:
//!
//! 1. Save the existing clipboard contents.
//! 2. Place the new text on the clipboard.
//! 3. Re-activate the source application (Cicero's window is currently key).
//! 4. Wait briefly for the focus change to settle.
//! 5. Post a synthetic ⌘+V.
//! 6. Wait long enough for the source app to consume the paste.
//! 7. Restore the saved clipboard contents.
//!
//! Without step 4 the ⌘+V tends to fire while focus is still in-flight and
//! ends up consumed by the wrong window. Without step 6 the restore in
//! step 7 can race with the paste consumer in the source app.

use std::thread;
use std::time::Duration;

use super::{Pid, PlatformError, clipboard, frontmost, keys};

/// Delay between activating the source app and posting ⌘+V.
const FOCUS_SETTLE: Duration = Duration::from_millis(120);

/// Delay between posting ⌘+V and restoring the clipboard.
///
/// Some applications (notably Electron-based) read the clipboard
/// asynchronously after the keystroke; restoring too eagerly causes them to
/// paste the *previous* clipboard contents instead of the new text.
const PASTE_CONSUME: Duration = Duration::from_millis(200);

/// Paste `text` into the application identified by `pid`.
///
/// Replaces whatever is currently selected in that application — exactly
/// the inverse of the `capture_selection` flow.
///
/// # Errors
/// Propagates errors from clipboard access, application activation, or
/// keystroke synthesis. The most common failure mode in practice is
/// [`PlatformError::AppNotFound`] — the user closed the source application
/// while the Cicero window was open.
pub fn paste_to(pid: Pid, text: &str) -> Result<(), PlatformError> {
    let saved = clipboard::read().unwrap_or_default();

    clipboard::write(text)?;
    frontmost::activate(pid)?;
    thread::sleep(FOCUS_SETTLE);

    keys::press_cmd_v()?;

    thread::sleep(PASTE_CONSUME);

    if !saved.is_empty() {
        clipboard::write(&saved)?;
    }

    Ok(())
}
