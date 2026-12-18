//! Everything that is macOS: the clipboard, pressing keys, and the application in front.
//!
//! - in and out: text, and [`Pid`]s;
//! - not here: when to do any of it, which is `hotkey` and `commands`.
//!
//! The functions here block for up to a second, because they wait for other applications. Call them
//! from a thread that has nothing else to do, never from the main one: that one draws the window.

mod clipboard;
mod frontmost;
mod keys;
mod selection;

pub(crate) use clipboard::Clipboard;
pub(crate) use frontmost::{Pid, activate, current_app, own_pid};
pub(crate) use keys::{ask_for_permission, may_press_keys};
pub(crate) use selection::{capture, replace};

/// Why macOS did not do what we asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum PlatformError {
    /// The clipboard did not take the text.
    #[error("the clipboard refused the text")]
    Clipboard,
    /// The user has not allowed us to press keys. macOS drops them without an error, so we ask before.
    #[error(
        "Cicero may not press ⌘C and ⌘V. Allow it in System Settings → Privacy & Security → Accessibility"
    )]
    NotAllowed,
    /// macOS could not make the key press. It gives no reason.
    #[error("macOS could not make a key press")]
    KeyPress,
    /// The application ended while our window was open.
    #[error("the application the text came from is gone")]
    AppGone,
}
