//! System clipboard read/write.
//!
//! Wraps the [`arboard`] crate so the rest of the codebase deals in
//! [`PlatformError`] rather than `arboard::Error`.
//!
//! Only UTF-8 text is supported. Save-and-restore operations elsewhere in
//! the platform layer therefore preserve text contents only; if the user had
//! an image or RTF on the clipboard it will be lost. This limitation is
//! acceptable for the prototype and is documented in `DESIGN.md`.

use arboard::Clipboard;
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSPasteboard;

use super::PlatformError;

/// Monotonically increasing token of the system pasteboard's state.
///
/// Returned by [`change_count`]; identical values across two reads mean the
/// pasteboard contents have not been replaced in between. Crucially this
/// reflects writes by *any* application — Cicero uses it to detect when a
/// synthetic ⌘+C has actually been processed by the target app, rather
/// than guessing with a fixed sleep.
///
/// Apple's underlying type is `NSInteger`, which is `isize` on every
/// platform we target.
pub type ChangeCount = isize;

/// Read the current change-count of the system general pasteboard.
///
/// Used by [`crate::platform::capture`] to wait until the source application
/// has actually responded to a synthetic ⌘+C, instead of guessing.
#[must_use]
pub fn change_count() -> ChangeCount {
    autoreleasepool(|_| NSPasteboard::generalPasteboard().changeCount())
}

/// Read the clipboard as UTF-8 text.
///
/// Returns an empty string if the clipboard does not currently contain text
/// (this is an expected outcome, not an error).
///
/// # Errors
/// Returns [`PlatformError::Clipboard`] if the underlying clipboard service
/// could not be opened or read for reasons other than "no text available".
pub fn read() -> Result<String, PlatformError> {
    let mut cb = Clipboard::new().map_err(|e| PlatformError::Clipboard(e.to_string()))?;
    match cb.get_text() {
        Ok(text) => Ok(text),
        Err(arboard::Error::ContentNotAvailable) => Ok(String::new()),
        Err(e) => Err(PlatformError::Clipboard(e.to_string())),
    }
}

/// Replace the clipboard contents with `text`.
///
/// # Errors
/// Returns [`PlatformError::Clipboard`] if the underlying clipboard service
/// could not be opened or written.
pub fn write(text: &str) -> Result<(), PlatformError> {
    let mut cb = Clipboard::new().map_err(|e| PlatformError::Clipboard(e.to_string()))?;
    cb.set_text(text)
        .map_err(|e| PlatformError::Clipboard(e.to_string()))
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    //! These tests touch the real macOS clipboard. They are marked with
    //! `#[ignore]` so CI on a headless box does not run them and clobber
    //! whatever happens to be on a developer's pasteboard. Run locally with:
    //!
    //! ```text
    //! cargo test --package cicero -- --ignored --test-threads=1
    //! ```

    use super::*;
    use serial_test::serial;

    #[test]
    #[ignore = "touches real macOS clipboard"]
    #[serial]
    fn write_then_read_roundtrips_ascii() {
        write("cicero-test-ascii").expect("clipboard write");
        let got = read().expect("clipboard read");
        assert_eq!(got, "cicero-test-ascii");
    }

    #[test]
    #[ignore = "touches real macOS clipboard"]
    #[serial]
    fn write_then_read_roundtrips_unicode() {
        // Mixed scripts + emoji + diacritics exercise multi-byte UTF-8
        // round-tripping through the macOS pasteboard.
        let sample = "naïve façade — こんにちは 🌍";
        write(sample).expect("clipboard write");
        let got = read().expect("clipboard read");
        assert_eq!(got, sample);
    }

    #[test]
    #[ignore = "touches real macOS clipboard"]
    #[serial]
    fn read_returns_empty_after_writing_empty_string() {
        write("").expect("clipboard write");
        let got = read().expect("clipboard read");
        assert_eq!(got, "");
    }
}
