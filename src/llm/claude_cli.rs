//! [`LlmProvider`] backed by the `claude` CLI binary.
//!
//! Drives `claude --print --output-format stream-json
//! --include-partial-messages --verbose ...`, parses the JSONL output and
//! re-emits per-token deltas as [`LlmEvent::Chunk`]. The user is expected
//! to be logged in interactively with `claude /login` once. We do **not**
//! pass `--bare` — that strips keychain auth and refuses to run on a
//! subscription account.
//!
//! ## Stream format
//! Each stdout line is a JSON object. We only react to:
//!
//! ```json
//! {"type":"stream_event","event":{"type":"content_block_delta",
//!   "delta":{"type":"text_delta","text":"..."}}, ...}
//! ```
//!
//! Every other line type (`system`, `result`, `rate_limit_event`, etc.)
//! is ignored.

use serde::Deserialize;

use super::process::{ChunkParser, ParseOutcome, ProcessSpec, run};
use super::{LlmHandle, LlmProvider, LlmRequest, LlmSink};

/// Path / name of the CLI binary. Resolved via `$PATH`.
const CLAUDE_BIN: &str = "claude";

/// Concrete [`LlmProvider`] that spawns `claude --print ...`.
pub struct ClaudeCli {
    model: String,
    effort: String,
}

impl ClaudeCli {
    /// Construct a provider bound to a specific model + effort level.
    #[must_use]
    pub fn new(model: String, effort: String) -> Self {
        Self { model, effort }
    }
}

impl LlmProvider for ClaudeCli {
    fn submit(&self, request: LlmRequest, sink: Box<dyn LlmSink>) -> LlmHandle {
        let spec = ProcessSpec {
            binary: CLAUDE_BIN,
            args: build_args(&self.model, &self.effort, &request.system_prompt),
            stdin_payload: format_user_message(&request),
            parse_chunk: chunk_parser(),
            agent_label: "claude",
        };
        run(spec, sink)
    }
}

fn build_args(model: &str, effort: &str, system_prompt: &str) -> Vec<String> {
    vec![
        "--print".into(),
        "--model".into(),
        model.into(),
        "--effort".into(),
        effort.into(),
        "--no-session-persistence".into(),
        // Disable built-in tools — we want a pure text transform.
        "--tools".into(),
        String::new(),
        "--output-format".into(),
        "stream-json".into(),
        "--include-partial-messages".into(),
        "--verbose".into(),
        "--system-prompt".into(),
        system_prompt.into(),
    ]
}

fn format_user_message(request: &LlmRequest) -> String {
    if request.source.trim().is_empty() {
        request.instruction.clone()
    } else {
        format!(
            "Instruction: {}\n\nSource:\n{}",
            request.instruction, request.source
        )
    }
}

fn chunk_parser() -> ChunkParser {
    Box::new(|line: &str| match parse_text_delta(line) {
        Some(text) => ParseOutcome::Chunk(text),
        None => ParseOutcome::Skip,
    })
}

#[derive(Deserialize)]
struct OuterEvent<'a> {
    #[serde(rename = "type", borrow)]
    kind: &'a str,
    #[serde(borrow)]
    event: Option<InnerEvent<'a>>,
}

#[derive(Deserialize)]
struct InnerEvent<'a> {
    #[serde(rename = "type", borrow)]
    kind: &'a str,
    delta: Option<Delta>,
}

#[derive(Deserialize)]
struct Delta {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

fn parse_text_delta(line: &str) -> Option<String> {
    let outer: OuterEvent<'_> = serde_json::from_str(line).ok()?;
    if outer.kind != "stream_event" {
        return None;
    }
    let inner = outer.event?;
    if inner.kind != "content_block_delta" {
        return None;
    }
    let delta = inner.delta?;
    if delta.kind != "text_delta" {
        return None;
    }
    delta.text
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_text_delta_line() {
        let line = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"hello"}},"session_id":"x","uuid":"y"}"#;
        assert_eq!(parse_text_delta(line).as_deref(), Some("hello"));
    }

    #[test]
    fn ignores_non_stream_events() {
        let line = r#"{"type":"system","subtype":"init"}"#;
        assert!(parse_text_delta(line).is_none());
    }

    #[test]
    fn ignores_non_text_delta_events() {
        let line = r#"{"type":"stream_event","event":{"type":"message_start"}}"#;
        assert!(parse_text_delta(line).is_none());
    }

    #[test]
    fn ignores_garbage_lines() {
        assert!(parse_text_delta("").is_none());
        assert!(parse_text_delta("not json").is_none());
        assert!(parse_text_delta("{}").is_none());
    }

    #[test]
    fn user_message_format_includes_source() {
        let req = LlmRequest {
            system_prompt: "sys".into(),
            instruction: "Translate".into(),
            source: "Hello".into(),
        };
        assert_eq!(
            format_user_message(&req),
            "Instruction: Translate\n\nSource:\nHello"
        );
    }

    #[test]
    fn user_message_format_omits_empty_source() {
        let req = LlmRequest {
            system_prompt: "sys".into(),
            instruction: "write a haiku about rust".into(),
            source: String::new(),
        };
        assert_eq!(format_user_message(&req), "write a haiku about rust");
    }

    #[test]
    fn user_message_format_treats_whitespace_source_as_empty() {
        let req = LlmRequest {
            system_prompt: "sys".into(),
            instruction: "say hi".into(),
            source: "   \n\t  ".into(),
        };
        assert_eq!(format_user_message(&req), "say hi");
    }
}
