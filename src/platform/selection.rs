//! Reading the selected text of another application, and replacing it.
//!
//! macOS has no call for either that works everywhere. So we press ⌘C and read the clipboard, and put
//! text on the clipboard and press ⌘V. The Accessibility API would leave the clipboard alone, but most
//! Electron applications do not answer it.

use std::thread;
use std::time::{Duration, Instant};

use objc2::rc::autoreleasepool;
use tracing::{debug, warn};

use super::PlatformError;
use super::clipboard::Clipboard;
use super::frontmost::{self, Pid};
use super::keys::{self, Key};

/// How often we look at the clipboard.
const LOOK: Duration = Duration::from_millis(5);

/// How long an application may take to copy. The slow ones need 300 ms. It is also what the user waits
/// when nothing is selected.
const COPY_TIME: Duration = Duration::from_millis(500);

/// An application empties the clipboard first and writes to it after that. This is how long the text may
/// stay away before we say that there is none, as after copying a picture.
const TEXT_TIME: Duration = Duration::from_millis(100);

/// How long the user may hold the keys of the hotkey. Most let go within 100–200 ms.
const RELEASE_TIME: Duration = Duration::from_millis(200);

/// How long an application takes to come to the front. Before that, ⌘V goes to the wrong window.
const FOCUS_TIME: Duration = Duration::from_millis(120);

/// How long an application takes to read the clipboard after ⌘V. Electron does it some time later, and
/// would paste what we put back.
const PASTE_TIME: Duration = Duration::from_millis(200);

/// The text selected in the application in front. Empty when nothing is selected.
pub(crate) fn capture() -> Result<String, PlatformError> {
    autoreleasepool(|_pool| {
        keys::wait_for_release(RELEASE_TIME);
        copied(&Clipboard::system(), || keys::press_with_command(Key::C))
    })
}

/// Puts `text` in the place of what is selected in that application.
pub(crate) fn replace(pid: Pid, text: &str) -> Result<(), PlatformError> {
    autoreleasepool(|_pool| {
        with_text(&Clipboard::system(), text, || {
            frontmost::activate(pid)?;
            thread::sleep(FOCUS_TIME);
            keys::press_with_command(Key::V)?;
            thread::sleep(PASTE_TIME);
            Ok(())
        })
    })
}

/// The text that `copy` brings to the clipboard, which is then as it was before.
fn copied(
    clipboard: &Clipboard,
    copy: impl FnOnce() -> Result<(), PlatformError>,
) -> Result<String, PlatformError> {
    let before = clipboard.change_count();
    let saved = clipboard.save();
    let started = Instant::now();
    copy()?;
    // The same text as before is a selection too: the user may have just copied it. So the count of
    // changes decides, and not the text.
    if !within(COPY_TIME, || clipboard.change_count() != before) {
        debug!("nothing was copied: no selection");
        return Ok(String::new());
    }
    within(TEXT_TIME, || !clipboard.text().is_empty());
    let text = clipboard.text();
    debug!(elapsed = ?started.elapsed(), bytes = text.len(), "read the selection");
    if let Err(error) = clipboard.restore(&saved) {
        warn!(%error, "cannot put back what was on the clipboard");
    }
    Ok(text)
}

/// Does `paste` while `text` is on the clipboard. Afterwards the clipboard is as it was before, also
/// when pasting failed.
fn with_text(
    clipboard: &Clipboard,
    text: &str,
    paste: impl FnOnce() -> Result<(), PlatformError>,
) -> Result<(), PlatformError> {
    let saved = clipboard.save();
    let pasted = clipboard.set_text(text).and_then(|()| paste());
    if let Err(error) = clipboard.restore(&saved) {
        warn!(%error, "cannot put back what was on the clipboard");
    }
    pasted
}

/// Waits for something to become true. Returns whether it did in time.
fn within(limit: Duration, is_true: impl Fn() -> bool) -> bool {
    let started = Instant::now();
    loop {
        if is_true() {
            return true;
        }
        if started.elapsed() >= limit {
            return false;
        }
        thread::sleep(LOOK);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::clipboard::tests::private;

    #[test]
    fn the_selection_is_read_and_the_clipboard_is_as_before() {
        let clipboard = private();
        clipboard.set_text("the user's").unwrap();

        let selected = copied(&clipboard, || clipboard.set_text("selected"));

        assert_eq!(selected, Ok("selected".to_owned()));
        assert_eq!(clipboard.text(), "the user's");
    }

    #[test]
    fn a_selection_equal_to_the_clipboard_is_a_selection() {
        let clipboard = private();
        clipboard.set_text("same").unwrap();

        assert_eq!(
            copied(&clipboard, || clipboard.set_text("same")),
            Ok("same".to_owned())
        );
    }

    #[test]
    fn without_a_selection_there_is_no_text() {
        let clipboard = private();
        clipboard.set_text("the user's").unwrap();

        assert_eq!(copied(&clipboard, || Ok(())), Ok(String::new()));
        assert_eq!(clipboard.text(), "the user's");
    }

    #[test]
    fn the_clipboard_is_as_before_also_when_pasting_fails() {
        let clipboard = private();
        clipboard.set_text("the user's").unwrap();

        let pasted = with_text(&clipboard, "new", || {
            assert_eq!(clipboard.text(), "new");
            Err(PlatformError::AppGone)
        });

        assert_eq!(pasted, Err(PlatformError::AppGone));
        assert_eq!(clipboard.text(), "the user's");
    }
}
