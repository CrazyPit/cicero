//! Domain types.
//!
//! Pure, platform-independent data structures shared throughout Cicero.
//! This module has no dependencies on Tauri, `AppKit`, or any other I/O
//! layer; it exists to be trivially testable and to give the rest of the
//! codebase a shared vocabulary. Agent-related types (`AgentKind`,
//! `Model`, `Event`…) come from the [`agentmux`] crate.

use serde::{Deserialize, Serialize};

/// A configurable shortcut that fills the prompt bar and runs immediately.
///
/// The first nine actions in the user's library are mapped to ⌘1–⌘9;
/// the rest are mouse-only until the action picker UI lands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickAction {
    /// Stable identifier — used to match against runtime state and config
    /// files. Lower-case ASCII, no whitespace.
    pub id: String,
    /// Short label shown next to the ⌘N badge in the left rail.
    pub name: String,
    /// Instruction sent to the LLM as the user-facing prompt. Pre-fills
    /// the prompt textarea when the action is picked.
    pub prompt: String,
}

impl QuickAction {
    /// Shorthand constructor — used in tests; production [`QuickAction`]s
    /// come from `~/.cicero/config.yml` via [`crate::config`].
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            prompt: prompt.into(),
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn quick_action_serialises_with_expected_fields() {
        let a = QuickAction::new("en", "Translate", "do it");
        let json = serde_json::to_string(&a).expect("serialisation cannot fail for this shape");
        assert_eq!(json, r#"{"id":"en","name":"Translate","prompt":"do it"}"#);
    }

    #[test]
    fn quick_action_round_trips_through_yaml() {
        let original = QuickAction::new("en", "Translate", "do it");
        let yaml = serde_norway::to_string(&original).expect("yaml serialisation");
        let restored: QuickAction = serde_norway::from_str(&yaml).expect("yaml parse");
        assert_eq!(original, restored);
    }
}
