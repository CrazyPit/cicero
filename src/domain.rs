//! Domain types.
//!
//! Pure, platform-independent data structures shared throughout Cicero.
//! This module has no dependencies on Tauri, `AppKit`, or any other I/O
//! layer; it exists to be trivially testable and to give the rest of the
//! codebase a shared vocabulary.

use serde::{Deserialize, Serialize};

/// Which console agent Cicero shells out to.
///
/// All three are interactive CLIs we drive in non-interactive ("print")
/// mode. Each has its own way of accepting a model, an effort/reasoning
/// level, and a stream output format — see [`crate::llm`] for the per-
/// agent implementations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AgentKind {
    /// Anthropic Claude Code (`claude` binary).
    #[default]
    Claude,
    /// `OpenAI` Codex (`codex` binary).
    Codex,
    /// Cursor agent (`cursor-agent` binary).
    Cursor,
}

impl AgentKind {
    /// All known agents, in display order.
    #[must_use]
    pub fn all() -> &'static [AgentKind] {
        &[AgentKind::Claude, AgentKind::Codex, AgentKind::Cursor]
    }

    /// Stable lower-case identifier used in YAML and JSON.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            AgentKind::Claude => "claude",
            AgentKind::Codex => "codex",
            AgentKind::Cursor => "cursor",
        }
    }

    /// Human-readable label shown in the header pill.
    #[must_use]
    pub fn display_name(self) -> &'static str {
        match self {
            AgentKind::Claude => "Claude",
            AgentKind::Codex => "Codex",
            AgentKind::Cursor => "Cursor",
        }
    }

    /// Curated model options shown in the model picker for this agent.
    ///
    /// Hard-coded for Claude and Codex — neither exposes a model-listing
    /// command, and the IDs we ship cover the public alias surface. For
    /// Cursor this returns only a tiny fallback list; the real listing
    /// is fetched at runtime via `cursor-agent models` (the account has
    /// ~100 model variants, far too many to hard-code) and merged in
    /// by the UI layer.
    #[must_use]
    pub fn models(self) -> &'static [&'static str] {
        match self {
            AgentKind::Claude => &["opus", "sonnet", "haiku"],
            AgentKind::Codex => &["gpt-5", "gpt-5-codex", "o3", "o3-mini"],
            AgentKind::Cursor => &["auto", "claude-4.5-sonnet"],
        }
    }

    /// Effort / reasoning levels supported by this agent. Empty if the
    /// agent has no notion of effort (Cursor encodes it in the model
    /// name instead).
    #[must_use]
    pub fn efforts(self) -> &'static [&'static str] {
        match self {
            AgentKind::Claude => &["low", "medium", "high", "xhigh", "max"],
            AgentKind::Codex => &["minimal", "low", "medium", "high"],
            AgentKind::Cursor => &[],
        }
    }

    /// Default model used when the user has not chosen one for this agent.
    #[must_use]
    pub fn default_model(self) -> &'static str {
        self.models()[0]
    }

    /// Default effort, or `None` if the agent has no effort concept.
    #[must_use]
    pub fn default_effort(self) -> Option<&'static str> {
        match self {
            AgentKind::Claude | AgentKind::Codex => Some("medium"),
            AgentKind::Cursor => None,
        }
    }

    /// Whether this agent accepts an effort parameter at all.
    #[must_use]
    pub fn supports_effort(self) -> bool {
        !self.efforts().is_empty()
    }
}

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

    #[test]
    fn agent_kind_id_is_stable_lowercase() {
        assert_eq!(AgentKind::Claude.id(), "claude");
        assert_eq!(AgentKind::Codex.id(), "codex");
        assert_eq!(AgentKind::Cursor.id(), "cursor");
    }

    #[test]
    fn agent_kind_round_trips_through_yaml() {
        for a in AgentKind::all() {
            let yaml = serde_norway::to_string(a).expect("yaml serialisation");
            let restored: AgentKind = serde_norway::from_str(&yaml).expect("yaml parse");
            assert_eq!(*a, restored);
        }
    }

    #[test]
    fn every_agent_has_at_least_one_model() {
        for a in AgentKind::all() {
            assert!(!a.models().is_empty(), "{} has no models", a.id());
            assert_eq!(a.default_model(), a.models()[0]);
        }
    }

    #[test]
    fn supports_effort_matches_efforts_list() {
        for a in AgentKind::all() {
            assert_eq!(a.supports_effort(), !a.efforts().is_empty());
            assert_eq!(a.default_effort().is_some(), a.supports_effort());
        }
    }
}
