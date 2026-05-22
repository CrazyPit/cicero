//! [`LlmProvider`] backed by the `codex` CLI binary.
//!
//! Drives `codex exec --json -c model=... -c reasoning_effort=...`,
//! reading the prompt from stdin. Codex emits JSONL events but, unlike
//! Claude or Cursor, does **not** stream per-token deltas — the
//! assistant's reply arrives in a single `item.completed` event at the
//! end. Cicero forwards that text as one [`LlmEvent::Chunk`], so the
//! Output pane fills in one paint rather than typewriter-style. The
//! plumbing is identical to the streaming case; only the visual feel
//! differs.
//!
//! ## Stream format
//! Each stdout line is a JSON object. We only react to:
//!
//! ```json
//! {"type":"item.completed","item":{"type":"agent_message","text":"..."}}
//! ```

use std::path::PathBuf;

use serde::Deserialize;

use super::process::{ChunkParser, ParseOutcome, ProcessSpec, run};
use super::{LlmHandle, LlmProvider, LlmRequest, LlmSink};

/// Path / name of the CLI binary. Resolved via `$PATH`.
const CODEX_BIN: &str = "codex";

/// Models known to work in `chatgpt` auth-mode. The Codex backend
/// rejects every other id with `invalid_request_error`, so picking from
/// a curated list keeps the picker honest. (We probed `gpt-5`,
/// `gpt-5-codex`, `o3`, `o4-mini`, `gpt-5.5-codex`, `gpt-5.6` — only
/// `gpt-5.5` passes.)
const CHATGPT_MODELS: &[&str] = &["gpt-5.5"];

/// Models offered when the user is authenticated via `api_key`. The
/// surface is larger here; we keep a small curated list rather than
/// every variant. The user can edit `~/.cicero/config.yml` directly
/// for anything unusual.
const API_KEY_MODELS: &[&str] = &["gpt-5", "gpt-5-codex", "gpt-5.5", "o3", "o3-mini"];

/// Return the list of model ids that work for the currently configured
/// Codex auth mode. Reads `~/.codex/auth.json` to decide; falls back to
/// the `ChatGPT` list if the file is missing or malformed (it is the
/// safer / smaller surface).
#[must_use]
pub fn list_supported_models() -> Vec<&'static str> {
    if is_chatgpt_auth() {
        CHATGPT_MODELS.to_vec()
    } else {
        API_KEY_MODELS.to_vec()
    }
}

/// Best-effort detection of Codex auth mode. Returns true on missing /
/// malformed auth file (safer default — `ChatGPT`-mode is the more
/// restrictive surface, so picking it cannot expose models that would
/// silently break a `ChatGPT` user).
fn is_chatgpt_auth() -> bool {
    let Some(home) = dirs::home_dir() else {
        return true;
    };
    let path: PathBuf = home.join(".codex").join("auth.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return true;
    };
    serde_json::from_str::<AuthFile>(&raw)
        .ok()
        .and_then(|a| a.auth_mode)
        .is_none_or(|m| m == "chatgpt")
}

#[derive(Deserialize)]
struct AuthFile {
    auth_mode: Option<String>,
}

/// Concrete [`LlmProvider`] that spawns `codex exec --json ...`.
pub struct CodexCli {
    model: String,
    effort: String,
}

impl CodexCli {
    /// Construct a provider bound to a specific model + reasoning effort.
    #[must_use]
    pub fn new(model: String, effort: String) -> Self {
        Self { model, effort }
    }
}

impl LlmProvider for CodexCli {
    fn submit(&self, request: LlmRequest, sink: Box<dyn LlmSink>) -> LlmHandle {
        let spec = ProcessSpec {
            binary: CODEX_BIN,
            args: build_args(&self.model, &self.effort),
            stdin_payload: format_user_message(&request),
            parse_chunk: chunk_parser(),
            agent_label: "codex",
        };
        run(spec, sink)
    }
}

fn build_args(model: &str, effort: &str) -> Vec<String> {
    // Codex has no `--system-prompt` equivalent — the system prompt is
    // folded into the user message before stdin is written.
    vec![
        "exec".into(),
        "--json".into(),
        "--skip-git-repo-check".into(),
        "--ephemeral".into(),
        "-s".into(),
        "read-only".into(),
        "-c".into(),
        format!("model={model}"),
        "-c".into(),
        format!("reasoning_effort={effort}"),
    ]
}

fn format_user_message(request: &LlmRequest) -> String {
    let body = if request.source.trim().is_empty() {
        request.instruction.clone()
    } else {
        format!(
            "Instruction: {}\n\nSource:\n{}",
            request.instruction, request.source
        )
    };
    // Codex doesn't expose a `--system-prompt` flag, so we prepend the
    // system instruction to the user message. The trailing marker keeps
    // the two sections visibly separated for the model.
    format!("{}\n\n---\n\n{}", request.system_prompt, body)
}

fn chunk_parser() -> ChunkParser {
    Box::new(|line: &str| classify(line))
}

#[derive(Deserialize)]
struct OuterEvent<'a> {
    #[serde(rename = "type", borrow)]
    kind: &'a str,
    item: Option<Item>,
    message: Option<String>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct InnerErrorEnvelope {
    error: Option<InnerError>,
}

#[derive(Deserialize)]
struct InnerError {
    message: Option<String>,
}

fn classify(line: &str) -> ParseOutcome {
    let Ok(outer) = serde_json::from_str::<OuterEvent<'_>>(line) else {
        return ParseOutcome::Skip;
    };
    match outer.kind {
        "item.completed" => match outer.item {
            Some(item) if item.kind == "agent_message" => match item.text {
                Some(t) => ParseOutcome::Chunk(t),
                None => ParseOutcome::Skip,
            },
            _ => ParseOutcome::Skip,
        },
        "error" => ParseOutcome::Error(extract_error_message(outer.message.as_deref())),
        _ => ParseOutcome::Skip,
    }
}

fn extract_error_message(raw: Option<&str>) -> String {
    let Some(raw) = raw else {
        return "codex returned an error event with no message".to_owned();
    };
    // Codex wraps the upstream error in a JSON string. Try to peel it.
    serde_json::from_str::<InnerErrorEnvelope>(raw)
        .ok()
        .and_then(|env| env.error.and_then(|e| e.message))
        .unwrap_or_else(|| raw.to_owned())
}


#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn chunk_text(o: ParseOutcome) -> Option<String> {
        match o {
            ParseOutcome::Chunk(t) => Some(t),
            _ => None,
        }
    }

    #[test]
    fn parses_agent_message_text() {
        let line = r#"{"type":"item.completed","item":{"id":"item_0","type":"agent_message","text":"ok"}}"#;
        assert_eq!(chunk_text(classify(line)).as_deref(), Some("ok"));
    }

    #[test]
    fn ignores_thread_started() {
        let line = r#"{"type":"thread.started","thread_id":"abc"}"#;
        assert!(matches!(classify(line), ParseOutcome::Skip));
    }

    #[test]
    fn ignores_turn_completed() {
        let line = r#"{"type":"turn.completed","usage":{"input_tokens":24816}}"#;
        assert!(matches!(classify(line), ParseOutcome::Skip));
    }

    #[test]
    fn ignores_non_agent_message_items() {
        let line = r#"{"type":"item.completed","item":{"type":"tool_use","text":"x"}}"#;
        assert!(matches!(classify(line), ParseOutcome::Skip));
    }

    #[test]
    fn user_message_prepends_system_prompt() {
        let req = LlmRequest {
            system_prompt: "be terse".into(),
            instruction: "translate".into(),
            source: "hello".into(),
        };
        let msg = format_user_message(&req);
        assert!(msg.starts_with("be terse"));
        assert!(msg.contains("---"));
        assert!(msg.contains("Instruction: translate"));
        assert!(msg.contains("Source:\nhello"));
    }

    #[test]
    fn user_message_omits_source_when_empty() {
        let req = LlmRequest {
            system_prompt: "sys".into(),
            instruction: "write a haiku".into(),
            source: String::new(),
        };
        let msg = format_user_message(&req);
        assert!(msg.ends_with("write a haiku"));
    }

    #[test]
    fn classify_extracts_error_event_message() {
        let line = r#"{"type":"error","message":"{\"type\":\"error\",\"status\":400,\"error\":{\"type\":\"invalid_request_error\",\"message\":\"The 'gpt-5' model is not supported when using Codex with a ChatGPT account.\"}}"}"#;
        match classify(line) {
            ParseOutcome::Error(msg) => {
                assert!(msg.contains("not supported"));
                assert!(msg.contains("ChatGPT account"));
            }
            _ => panic!("expected Error outcome"),
        }
    }

    #[test]
    fn classify_falls_back_to_raw_when_error_envelope_unparseable() {
        let line = r#"{"type":"error","message":"plain error string"}"#;
        match classify(line) {
            ParseOutcome::Error(msg) => assert_eq!(msg, "plain error string"),
            _ => panic!("expected Error outcome"),
        }
    }
}
