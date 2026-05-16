//! [`LlmProvider`] backed by the `claude` CLI binary.
//!
//! Cicero shells out to `claude --print --output-format stream-json
//! --include-partial-messages --verbose ...` and re-emits the per-token
//! deltas as [`LlmEvent::Chunk`]. The user is expected to be logged in
//! interactively with `claude /login` once; we deliberately do **not**
//! pass `--bare`, because that mode strips keychain auth and refuses to
//! run on a subscription account.
//!
//! ## Why subprocess?
//! The user has chosen to delegate to the Claude Code CLI for now, in
//! preference to a direct API call. That trades cold-start latency
//! (~1.5 – 2 s while the CLI loads MCP servers and skills) for the
//! convenience of reusing their subscription. The trait boundary in
//! [`super::LlmProvider`] makes it cheap to swap in a `reqwest`-based
//! provider later.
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

#![allow(clippy::needless_pass_by_value)] // worker-thread args are moved across the spawn boundary

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use serde::Deserialize;
use tracing::{debug, error, info, warn};

use super::{LlmEvent, LlmHandle, LlmProvider, LlmRequest, LlmSink};

/// Path / name of the CLI binary. Resolved via `$PATH`.
const CLAUDE_BIN: &str = "claude";

/// Concrete [`LlmProvider`] that spawns `claude --print ...`.
pub struct ClaudeCli;

impl ClaudeCli {
    /// Construct a new provider. Stateless — safe to share via `Arc`.
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Default for ClaudeCli {
    fn default() -> Self {
        Self::new()
    }
}

impl LlmProvider for ClaudeCli {
    fn submit(&self, request: LlmRequest, sink: Box<dyn LlmSink>) -> LlmHandle {
        let child_slot: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
        let cancelled = Arc::new(AtomicBool::new(false));

        let child_for_cancel = Arc::clone(&child_slot);
        let cancelled_for_cancel = Arc::clone(&cancelled);

        let child_for_worker = Arc::clone(&child_slot);
        let cancelled_for_worker = Arc::clone(&cancelled);

        thread::spawn(move || {
            run_generation(request, sink, child_for_worker, cancelled_for_worker);
        });

        LlmHandle::new(Box::new(move || {
            cancelled_for_cancel.store(true, Ordering::SeqCst);
            let mut guard = child_for_cancel
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(mut child) = guard.take()
                && let Err(err) = child.kill()
            {
                warn!(%err, "failed to kill claude subprocess on cancel");
            }
        }))
    }
}

fn run_generation(
    request: LlmRequest,
    sink: Box<dyn LlmSink>,
    child_slot: Arc<Mutex<Option<Child>>>,
    cancelled: Arc<AtomicBool>,
) {
    let started = std::time::Instant::now();
    info!(
        instruction_len = request.instruction.len(),
        source_len = request.source.len(),
        "spawning claude"
    );

    let mut child = match spawn(&request) {
        Ok(c) => c,
        Err(err) => {
            error!(%err, "spawn failed");
            sink.emit(LlmEvent::Error {
                message: format!("failed to spawn claude: {err}"),
            });
            return;
        }
    };

    let pid = child.id();
    info!(pid, "claude started");

    if let Some(mut stdin) = child.stdin.take() {
        let user_message = format_user_message(&request);
        if let Err(err) = stdin.write_all(user_message.as_bytes()) {
            error!(%err, "stdin write failed");
            sink.emit(LlmEvent::Error {
                message: format!("failed to write to claude stdin: {err}"),
            });
            let _ = child.kill();
            return;
        }
        debug!(
            user_msg_len = user_message.len(),
            "wrote user message to stdin"
        );
        // Dropping `stdin` closes the pipe; without this, claude waits for
        // more input forever.
    }

    let Some(stdout) = child.stdout.take() else {
        sink.emit(LlmEvent::Error {
            message: "claude stdout was not captured".into(),
        });
        let _ = child.kill();
        return;
    };

    // Hand the child to the cancel slot so external cancellation can
    // kill it.
    {
        let mut guard = child_slot.lock().unwrap_or_else(PoisonError::into_inner);
        *guard = Some(child);
    }

    let reader = BufReader::new(stdout);
    let mut line_count = 0usize;
    let mut chunk_count = 0usize;
    for line in reader.lines() {
        match line {
            Ok(raw) => {
                line_count += 1;
                if let Some(chunk) = parse_text_delta(&raw) {
                    if chunk_count == 0 {
                        info!(elapsed_ms = started.elapsed().as_millis(), "first chunk");
                    }
                    chunk_count += 1;
                    sink.emit(LlmEvent::Chunk { text: chunk });
                } else if line_count <= 3 {
                    // Sample the first few non-delta lines for diagnosis.
                    debug!(line = %truncate(&raw, 200), "non-delta stdout line");
                }
            }
            Err(err) => {
                debug!(%err, "claude stdout read ended");
                break;
            }
        }
    }
    info!(
        line_count,
        chunk_count,
        elapsed_ms = started.elapsed().as_millis(),
        "stdout closed"
    );

    // Reap the child (or recover it if external cancellation already took it).
    let exit_status = {
        let mut guard = child_slot.lock().unwrap_or_else(PoisonError::into_inner);
        guard.as_mut().and_then(|c| c.wait().ok())
    };

    if cancelled.load(Ordering::SeqCst) {
        info!("emitting cancelled");
        sink.emit(LlmEvent::Cancelled);
    } else {
        match exit_status {
            Some(s) if s.success() => {
                info!(chunk_count, "emitting done");
                sink.emit(LlmEvent::Done);
            }
            Some(s) => {
                error!(?s, "claude exited non-zero");
                sink.emit(LlmEvent::Error {
                    message: format!("claude exited with status {s}"),
                });
            }
            None => {
                sink.emit(LlmEvent::Error {
                    message: "claude exited without status".into(),
                });
            }
        }
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        let mut end = max;
        while !s.is_char_boundary(end) && end > 0 {
            end -= 1;
        }
        format!("{}…", &s[..end])
    }
}

fn spawn(request: &LlmRequest) -> std::io::Result<Child> {
    let args: Vec<&str> = vec![
        "--print",
        "--model",
        "opus",
        "--effort",
        "medium",
        "--no-session-persistence",
        // Disable all built-in tools — we want a pure text transform.
        "--tools",
        "",
        "--output-format",
        "stream-json",
        "--include-partial-messages",
        "--verbose",
        "--system-prompt",
        &request.system_prompt,
    ];
    info!(
        bin = CLAUDE_BIN,
        args = ?args,
        "spawning command"
    );
    Command::new(CLAUDE_BIN)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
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

// ─── stream-json parsing ──────────────────────────────────────────────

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
