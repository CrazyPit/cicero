//! LLM provider layer.
//!
//! Cicero talks to a language model through a single narrow trait,
//! [`LlmProvider`]. The current concrete implementation,
//! [`claude_cli::ClaudeCli`], shells out to the `claude` CLI binary with
//! `--print --output-format stream-json`. A future API-based provider can
//! plug in behind the same trait without touching the UI or app layers.
//!
//! ## Streaming model
//! Generations are pushed to the UI via Tauri events rather than returned
//! as a `Stream<Item = ...>` — Tauri's IPC is already event-based, so
//! emitting from the worker thread is the simplest fit. The provider
//! itself only sees a [`LlmSink`] it can call to deliver chunks; the
//! Tauri-emitting sink is wired up in `crate::ui`.
//!
//! ## Cancellation
//! Each `submit` returns immediately and runs the generation on a worker
//! thread. The returned [`LlmHandle`] holds a process handle whose
//! `kill()` aborts the generation; the worker thread observes the
//! resulting EOF on stdout, emits a `Cancelled` event and exits.

pub mod claude_cli;
pub mod codex_cli;
pub mod cursor_cli;
pub mod process;

use std::sync::{Arc, Mutex};

use serde::Serialize;

use crate::domain::AgentKind;

/// A single request to the LLM.
#[derive(Debug, Clone)]
pub struct LlmRequest {
    /// System prompt — loaded from `~/.cicero/config.yml`.
    pub system_prompt: String,
    /// The instruction the user typed (or that a quick action provided).
    pub instruction: String,
    /// The source text captured from the host app, or empty if none.
    pub source: String,
}

/// Events emitted by the provider as a generation progresses.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LlmEvent {
    /// A streamed chunk of the assistant's text. UI appends to the output.
    Chunk {
        /// Text fragment to append.
        text: String,
    },
    /// The generation completed normally.
    Done,
    /// The generation was cancelled by the user (or a subsequent submit).
    Cancelled,
    /// The provider failed. The UI should surface `message` to the user.
    Error {
        /// Human-readable error description.
        message: String,
    },
}

/// Sink the provider calls to deliver events.
///
/// Implementations are typically Tauri-event emitters; in tests a vec-backed
/// sink captures events for assertion.
pub trait LlmSink: Send + Sync + 'static {
    /// Deliver a single event. Must be cheap and non-blocking.
    fn emit(&self, event: LlmEvent);
}

/// A boxed, once-callable cancellation closure stored inside [`LlmHandle`].
type CancelFn = Box<dyn FnOnce() + Send>;

/// Handle returned by [`LlmProvider::submit`] so the caller can cancel
/// the in-flight generation.
pub struct LlmHandle {
    cancel: Arc<Mutex<Option<CancelFn>>>,
}

impl LlmHandle {
    pub(crate) fn new(cancel: CancelFn) -> Self {
        Self {
            cancel: Arc::new(Mutex::new(Some(cancel))),
        }
    }

    /// Abort the underlying generation, if it is still running.
    ///
    /// Idempotent — calling twice does nothing the second time. The
    /// worker thread still emits an [`LlmEvent::Cancelled`] before
    /// exiting.
    pub fn cancel(self) {
        let mut guard = self
            .cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(f) = guard.take() {
            f();
        }
    }
}

/// The trait every concrete provider implements.
pub trait LlmProvider: Send + Sync {
    /// Submit `request`, streaming events into `sink`.
    ///
    /// Returns immediately. The actual work happens on a worker thread.
    fn submit(&self, request: LlmRequest, sink: Box<dyn LlmSink>) -> LlmHandle;
}

/// Build the concrete [`LlmProvider`] for the given agent configuration.
///
/// `effort` is ignored for agents that do not support an effort flag
/// (Cursor encodes it in the model name instead).
#[must_use]
pub fn build_provider(
    agent: AgentKind,
    model: String,
    effort: Option<String>,
) -> Box<dyn LlmProvider> {
    match agent {
        AgentKind::Claude => Box::new(claude_cli::ClaudeCli::new(
            model,
            effort.unwrap_or_else(|| agent.default_effort().unwrap_or("medium").to_owned()),
        )),
        AgentKind::Codex => Box::new(codex_cli::CodexCli::new(
            model,
            effort.unwrap_or_else(|| agent.default_effort().unwrap_or("medium").to_owned()),
        )),
        AgentKind::Cursor => Box::new(cursor_cli::CursorCli::new(model)),
    }
}
