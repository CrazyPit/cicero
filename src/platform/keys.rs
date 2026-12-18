//! Pressing ⌘C and ⌘V for the user.

use std::thread;
use std::time::{Duration, Instant};

use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation, CGKeyCode,
    CGPreflightPostEventAccess, CGRequestPostEventAccess,
};

use super::PlatformError;

/// How often we look whether the user still holds a key.
const LOOK: Duration = Duration::from_millis(10);

/// The keys we press.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Key {
    C,
    V,
}

impl Key {
    /// Its place on the keyboard.
    const fn code(self) -> CGKeyCode {
        match self {
            Self::C => 0x08,
            Self::V => 0x09,
        }
    }
}

/// Whether the user allows us to press keys.
pub(crate) fn may_press_keys() -> bool {
    CGPreflightPostEventAccess()
}

/// Shows the question of macOS. It does so once; afterwards only System Settings helps.
pub(crate) fn ask_for_permission() {
    CGRequestPostEventAccess();
}

/// Waits until the user lets go of ⌘, ⌃, ⌥ and ⇧, but no longer than `patience`.
///
/// They are still down when the hotkey fires. Most applications look at the key press alone. Some look
/// at the keyboard, see ⌃⌘C and copy nothing.
pub(crate) fn wait_for_release(patience: Duration) {
    let held = CGEventFlags::MaskCommand
        | CGEventFlags::MaskControl
        | CGEventFlags::MaskAlternate
        | CGEventFlags::MaskShift;
    let started = Instant::now();
    while CGEventSource::flags_state(CGEventSourceStateID::HIDSystemState).intersects(held)
        && started.elapsed() < patience
    {
        thread::sleep(LOOK);
    }
}

/// Presses ⌘ and this key, in whatever application is in front.
pub(crate) fn press_with_command(key: Key) -> Result<(), PlatformError> {
    if !may_press_keys() {
        return Err(PlatformError::NotAllowed);
    }
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    for is_down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), key.code(), is_down);
        let event = event.ok_or(PlatformError::KeyPress)?;
        CGEvent::set_flags(Some(&event), CGEventFlags::MaskCommand);
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    }
    Ok(())
}
