//! Application orchestration.
//!
//! Holds state that lives across the gap between the hotkey firing
//! (selection captured, source app remembered) and the user finishing
//! their edit (paste back, or just dismissing). Also tracks the currently
//! running LLM generation so a fresh prompt can cancel the previous one.

use std::sync::{Mutex, PoisonError};

use crate::config::Config;
use crate::domain::QuickAction;
use crate::llm::LlmHandle;
use crate::llm::cursor_cli::CursorModel;
use crate::platform::Pid;

/// Process-wide state shared between every async/sync handler.
///
/// Lives inside an `Arc` managed by Tauri's state container so commands,
/// the global-shortcut handler, and event emitters can reach it cheaply.
pub struct AppState {
    /// PID of the application that owned the most recently captured
    /// selection, or `None` if no capture is in progress.
    source_pid: Mutex<Option<Pid>>,
    /// Text captured by the most recent hotkey press, waiting for the
    /// frontend to pull it. `None` once consumed.
    pending_selection: Mutex<Option<String>>,
    /// Handle to the in-flight LLM generation, if any. Consumed by
    /// [`Self::cancel_current_generation`].
    current_generation: Mutex<Option<LlmHandle>>,
    /// User configuration. Loaded at startup, can be replaced at runtime
    /// by the settings view (which then persists the new value to
    /// `~/.cicero/config.yml`).
    config: Mutex<Config>,
    /// Cached output of `cursor-agent models`. Populated on first need
    /// (the call takes a second or two); cleared by [`Self::invalidate_cursor_models`].
    cursor_models: Mutex<Option<Vec<CursorModel>>>,
}

impl AppState {
    /// Construct an empty `AppState` bound to the given [`Config`].
    #[must_use]
    pub fn new(config: Config) -> Self {
        Self {
            source_pid: Mutex::new(None),
            pending_selection: Mutex::new(None),
            current_generation: Mutex::new(None),
            config: Mutex::new(config),
            cursor_models: Mutex::new(None),
        }
    }

    /// Get the cached Cursor model list, or `None` if not yet fetched.
    #[must_use]
    pub fn cached_cursor_models(&self) -> Option<Vec<CursorModel>> {
        Self::lock(&self.cursor_models).clone()
    }

    /// Replace the cached Cursor model list.
    pub fn set_cursor_models(&self, models: Vec<CursorModel>) {
        let mut guard = Self::lock(&self.cursor_models);
        *guard = Some(models);
    }

    /// Drop the cached Cursor model list so the next request re-fetches.
    pub fn invalidate_cursor_models(&self) {
        let mut guard = Self::lock(&self.cursor_models);
        *guard = None;
    }

    /// Snapshot of the current configuration. Cheap clone of the few hundred
    /// bytes the config occupies.
    #[must_use]
    pub fn snapshot_config(&self) -> Config {
        Self::lock(&self.config).clone()
    }

    /// Current system prompt, cloned.
    #[must_use]
    pub fn system_prompt(&self) -> String {
        Self::lock(&self.config).system_prompt.clone()
    }

    /// Current action library, cloned.
    #[must_use]
    pub fn actions(&self) -> Vec<QuickAction> {
        Self::lock(&self.config).actions.clone()
    }

    /// Replace the current configuration. Callers are responsible for
    /// persisting the new value to disk (typically via [`Config::save`]).
    pub fn replace_config(&self, new_config: Config) {
        let mut guard = Self::lock(&self.config);
        *guard = new_config;
    }

    /// Record `pid` as the source application for the current capture
    /// session, replacing any previous value.
    pub fn set_source_pid(&self, pid: Pid) {
        let mut guard = Self::lock(&self.source_pid);
        *guard = Some(pid);
    }

    /// Take (and clear) the recorded source-application PID.
    pub fn take_source_pid(&self) -> Option<Pid> {
        let mut guard = Self::lock(&self.source_pid);
        guard.take()
    }

    /// Store `text` as the selection waiting for the frontend to fetch.
    pub fn set_pending_selection(&self, text: String) {
        let mut guard = Self::lock(&self.pending_selection);
        *guard = Some(text);
    }

    /// Take (and clear) the pending selection text.
    pub fn take_pending_selection(&self) -> Option<String> {
        let mut guard = Self::lock(&self.pending_selection);
        guard.take()
    }

    /// Store `handle` as the in-flight LLM generation, cancelling any
    /// previous one.
    pub fn set_current_generation(&self, handle: LlmHandle) {
        let previous = {
            let mut guard = Self::lock(&self.current_generation);
            guard.replace(handle)
        };
        if let Some(prev) = previous {
            prev.cancel();
        }
    }

    /// Cancel the in-flight generation, if any. Idempotent.
    pub fn cancel_current_generation(&self) {
        let taken = {
            let mut guard = Self::lock(&self.current_generation);
            guard.take()
        };
        if let Some(h) = taken {
            h.cancel();
        }
    }

    fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        m.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::domain::QuickAction;

    fn test_config() -> Config {
        Config {
            agent: crate::domain::AgentKind::default(),
            model: "opus".into(),
            effort: Some("medium".into()),
            system_prompt: "sys".into(),
            actions: vec![QuickAction::new("en", "EN", "translate")],
        }
    }

    #[test]
    fn snapshot_returns_current_config() {
        let s = AppState::new(test_config());
        assert_eq!(s.snapshot_config().system_prompt, "sys");
        assert_eq!(s.actions().len(), 1);
        assert_eq!(s.system_prompt(), "sys");
    }

    #[test]
    fn replace_config_swaps_value() {
        let s = AppState::new(test_config());
        let replacement = Config {
            agent: crate::domain::AgentKind::default(),
            model: "opus".into(),
            effort: Some("medium".into()),
            system_prompt: "new prompt".into(),
            actions: vec![
                QuickAction::new("a", "A", "p1"),
                QuickAction::new("b", "B", "p2"),
            ],
        };
        s.replace_config(replacement);
        assert_eq!(s.system_prompt(), "new prompt");
        assert_eq!(s.actions().len(), 2);
    }

    #[test]
    fn new_state_has_no_source_pid() {
        let s = AppState::new(test_config());
        assert_eq!(s.take_source_pid(), None);
    }

    #[test]
    fn set_then_take_returns_value() {
        let s = AppState::new(test_config());
        s.set_source_pid(1234);
        assert_eq!(s.take_source_pid(), Some(1234));
    }

    #[test]
    fn take_clears_value() {
        let s = AppState::new(test_config());
        s.set_source_pid(1234);
        let _ = s.take_source_pid();
        assert_eq!(s.take_source_pid(), None);
    }

    #[test]
    fn set_overwrites_previous_value() {
        let s = AppState::new(test_config());
        s.set_source_pid(1);
        s.set_source_pid(2);
        assert_eq!(s.take_source_pid(), Some(2));
    }
}
