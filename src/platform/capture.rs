//! Capturing the user's current selection via the clipboard trick.
//!
//! macOS does not expose a universal "give me the selected text" API. The
//! technique used here — also used by Raycast, `PopClip`, `BoltAI` and
//! similar tools — is:
//!
//! 1. Read the pasteboard's change-count and current text contents.
//! 2. Post a synthetic ⌘+C against the frontmost application.
//! 3. Poll the change-count until it advances, signalling the app has
//!    actually written to the pasteboard.
//! 4. Read the new pasteboard contents — those are the selection.
//! 5. Restore the saved contents.
//!
//! Polling the change-count instead of sleeping a fixed interval is the
//! key reliability fix: Slack, Notion, and other Electron apps respond to
//! synthetic ⌘+C only after their async key-handler chain has run, which
//! can take anywhere from a few milliseconds to several hundred. A fixed
//! 100 ms wait races with them and reads stale clipboard contents in
//! roughly half of attempts.
//!
//! The Accessibility API (`AXUIElementCopyAttributeValue`) is a cleaner
//! alternative but fails on most Electron apps; see `DESIGN.md` for why
//! it is intentionally deferred.

use std::thread;
use std::time::{Duration, Instant};

use tracing::{debug, warn};

use super::{PlatformError, clipboard, keys};

/// Interval between pasteboard change-count polls after ⌘+C.
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Maximum total time spent waiting for the pasteboard to update.
///
/// Reached only when the source application produced no copy at all —
/// either the user had nothing selected, or the app ignored ⌘+C. Fast
/// applications return well under 50 ms.
const POLL_TIMEOUT: Duration = Duration::from_millis(500);

/// Capture the currently selected text from the frontmost application.
///
/// # Errors
/// Propagates errors from clipboard access ([`PlatformError::Clipboard`])
/// or keystroke synthesis ([`PlatformError::EventSource`] /
/// [`PlatformError::EventCreate`]). The saved clipboard is restored even
/// when an error occurs after the synthetic ⌘+C.
///
/// # Side effects
/// Mutates the system clipboard twice: once during the ⌘+C step and once
/// to restore the previous contents. Non-text contents (image, RTF,
/// custom UTI) on the clipboard at capture time are **not** preserved —
/// see [`crate::platform::clipboard`] for the rationale.
pub fn capture_selection() -> Result<String, PlatformError> {
    let initial_count = clipboard::change_count();
    let saved = clipboard::read().unwrap_or_default();
    debug!(initial_count, saved_len = saved.len(), "starting capture");

    let outcome = (|| -> Result<String, PlatformError> {
        keys::press_cmd_c()?;
        if let Some(elapsed) = poll_for_change(initial_count, POLL_TIMEOUT) {
            let after = clipboard::read()?;
            // changeCount advancing without content actually changing means
            // either the target app re-copied identical content, a clipboard
            // manager touched the pasteboard, or our own restore landed in
            // a race. In all of these the capture is not useful — surface
            // it as "empty" rather than re-showing what was already there.
            if after == saved {
                warn!(
                    ?elapsed,
                    "pasteboard change-count advanced but content matches previous; \
                     treating as no real capture"
                );
                Ok(String::new())
            } else {
                debug!(?elapsed, captured_len = after.len(), "captured selection");
                Ok(after)
            }
        } else {
            warn!(
                "pasteboard unchanged after {} ms — likely no selection or wrong frontmost app",
                POLL_TIMEOUT.as_millis()
            );
            Ok(String::new())
        }
    })();

    // Always restore the saved clipboard, even if the read above failed.
    // We skip restoration when nothing was saved: writing an empty string
    // would still bump the change-count and clobber any binary/RTF data
    // the user had previously.
    if !saved.is_empty()
        && let Err(err) = clipboard::write(&saved)
    {
        warn!(%err, "failed to restore previous clipboard contents");
    }

    outcome
}

/// Wait until the pasteboard's change-count differs from `initial`, or the
/// timeout elapses. Returns the elapsed time on success, `None` on timeout.
fn poll_for_change(initial: clipboard::ChangeCount, timeout: Duration) -> Option<Duration> {
    let started = Instant::now();
    let deadline = started + timeout;

    loop {
        if clipboard::change_count() != initial {
            return Some(started.elapsed());
        }
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(POLL_INTERVAL);
    }
}
