//! Platform layer.
//!
//! Encapsulates the macOS-specific primitives Cicero relies on:
//! - reading and writing the system clipboard
//! - synthesizing keyboard events (⌘+C, ⌘+V) via `CGEventPost`
//! - tracking and activating macOS applications via `NSWorkspace`
//! - capturing the current selection via the "clipboard trick"
//! - pasting text back into the source application
//!
//! Every function here returns a [`PlatformError`] on failure. The layer
//! deliberately exposes free functions rather than trait-based abstractions:
//! there is one concrete implementation per concern, and introducing traits
//! purely "for future flexibility" would violate the project rules in
//! `CLAUDE.md`. Traits will be introduced when (and only when) a second
//! implementation or a meaningful fake becomes necessary.

pub mod capture;
pub mod clipboard;
pub mod frontmost;
pub mod keys;
pub mod paste;

pub use frontmost::Pid;

use thiserror::Error;

/// Errors produced anywhere in the platform layer.
///
/// Each variant carries enough context for a human reading a log line to
/// understand which OS interaction failed, without leaking opaque error
/// strings from third-party crates higher up the stack.
#[derive(Debug, Error)]
pub enum PlatformError {
    /// Underlying clipboard access failed.
    #[error("clipboard error: {0}")]
    Clipboard(String),

    /// `CGEventSource::new` returned an error. Typically indicates the
    /// process lacks the Input Monitoring entitlement.
    #[error("failed to create CG event source")]
    EventSource,

    /// `CGEvent::new_keyboard_event` returned an error.
    #[error("failed to create CG keyboard event")]
    EventCreate,

    /// `NSWorkspace.frontmostApplication` returned nil.
    #[error("no frontmost application")]
    NoFrontmostApp,

    /// No `NSRunningApplication` matched the requested PID. The source app
    /// has probably exited between selection capture and paste-back.
    #[error("running application with pid {0} not found")]
    AppNotFound(Pid),
}
