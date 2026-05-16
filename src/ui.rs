//! Tauri commands exposed to the frontend.
//!
//! These are the only Rust entry points the HTML/JS UI is allowed to call.
//! Each command is a thin glue function: pulls dependencies out of the
//! Tauri state container, delegates to the right platform/llm call, and
//! converts errors into plain strings so the frontend can `await
//! invoke(...).catch(...)`.

#![allow(clippy::needless_pass_by_value)] // Tauri commands receive State, Window, AppHandle by value

use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tracing::{debug, error, warn};

use crate::app::AppState;
use crate::config::Config;
use crate::domain::QuickAction;
use crate::llm::claude_cli::ClaudeCli;
use crate::llm::{LlmEvent, LlmProvider, LlmRequest, LlmSink};
use crate::platform;

/// Tauri label of the window we deliver events to. Must match the label
/// in `tauri.conf.json` and the constant in `lib.rs`.
const MAIN_WINDOW: &str = "main";

/// Pull (and clear) the text captured by the most recent hotkey press.
///
/// Returns `None` if no capture is pending — used by the frontend to
/// initialise the Source pane on every show.
///
/// # Errors
/// Infallible from the user's perspective; the `Result` shape is the
/// Tauri convention.
#[tauri::command]
pub async fn take_pending_selection(
    state: State<'_, Arc<AppState>>,
) -> Result<Option<String>, String> {
    Ok(state.take_pending_selection())
}

/// Return the configured quick-action library.
///
/// The frontend calls this on startup and after every settings save to
/// render the left rail and look up prompts when the user hits ⌘N.
///
/// # Errors
/// Infallible.
#[tauri::command]
pub async fn get_actions(state: State<'_, Arc<AppState>>) -> Result<Vec<QuickAction>, String> {
    Ok(state.actions())
}

/// Return a full snapshot of the current config for the settings view.
///
/// # Errors
/// Infallible.
#[tauri::command]
pub async fn get_config(state: State<'_, Arc<AppState>>) -> Result<Config, String> {
    Ok(state.snapshot_config())
}

/// Persist a new configuration to `~/.cicero/config.yml` and update the
/// in-memory state.
///
/// # Errors
/// Returns a stringified [`crate::config::ConfigError`] if the YAML file
/// cannot be written. On error, the in-memory state is **not** updated.
#[tauri::command]
pub async fn update_config(config: Config, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    config.save().map_err(|e| e.to_string())?;
    state.replace_config(config);
    Ok(())
}

/// Kick off an LLM generation. Cancels any in-flight one first.
///
/// Events are emitted on the `llm-event` Tauri channel as
/// [`LlmEvent`]-shaped JSON; the frontend listens and appends `Chunk`
/// texts to the Output pane.
///
/// # Errors
/// Returns a plain-string error only if the call cannot be dispatched
/// (state lock, etc.). Provider-side failures arrive asynchronously as
/// `LlmEvent::Error`.
#[tauri::command]
pub async fn submit_prompt(
    source: String,
    instruction: String,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    let request = LlmRequest {
        system_prompt: state.system_prompt(),
        instruction,
        source,
    };
    let sink = Box::new(TauriEventSink::new(app));
    let provider = ClaudeCli::new();
    let handle = provider.submit(request, sink);
    state.set_current_generation(handle);
    Ok(())
}

/// Cancel any in-flight LLM generation without closing the window.
///
/// # Errors
/// Infallible.
#[tauri::command]
pub async fn cancel_generation(state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.cancel_current_generation();
    Ok(())
}

/// Replace the source-app selection with `text`, then hide the window.
///
/// Invoked by the frontend when the user accepts the output (plain Enter
/// with an empty prompt and a present output).
///
/// # Errors
/// Returns a plain-string error if no source application is recorded or
/// if any paste-back step fails.
#[tauri::command]
pub async fn paste_back(
    text: String,
    window: WebviewWindow,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    let Some(pid) = state.take_source_pid() else {
        warn!("paste_back called with no source application recorded");
        return Err("no source application recorded".into());
    };
    state.cancel_current_generation();
    window.hide().map_err(|e| e.to_string())?;
    platform::paste::paste_to(pid, &text).map_err(|e| e.to_string())
}

/// Close the Cicero window without paste-back.
///
/// Cancels any in-flight generation, hides the window, and re-activates
/// the recorded source application — without the explicit activate
/// macOS sometimes leaves Cicero as the frontmost app, and the next
/// hotkey-fire then captures from our own empty window.
///
/// # Errors
/// Returns a plain-string error only if hiding the window fails.
#[tauri::command]
pub async fn cancel(window: WebviewWindow, state: State<'_, Arc<AppState>>) -> Result<(), String> {
    state.cancel_current_generation();
    let source_pid = state.take_source_pid();
    window.hide().map_err(|e| e.to_string())?;
    if let Some(pid) = source_pid
        && let Err(err) = platform::frontmost::activate(pid)
    {
        warn!(%err, "failed to re-activate source app after cancel");
    }
    Ok(())
}

/// `LlmSink` that forwards every event to the frontend's main window.
///
/// We deliberately go through the [`WebviewWindow`] rather than
/// [`AppHandle::emit`]: in Tauri 2 the latter only reaches Rust-side
/// listeners, while `window.emit` is what the JS `__TAURI__.event.listen`
/// is wired to.
struct TauriEventSink {
    app: AppHandle,
}

impl TauriEventSink {
    fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl LlmSink for TauriEventSink {
    fn emit(&self, event: LlmEvent) {
        let Some(window) = self.app.get_webview_window(MAIN_WINDOW) else {
            error!("main window missing when emitting llm-event");
            return;
        };
        if let Err(err) = window.emit("llm-event", &event) {
            error!(%err, "failed to emit llm-event");
        } else if let LlmEvent::Chunk { text } = &event {
            debug!(len = text.len(), "emitted chunk");
        } else {
            debug!(?event, "emitted terminal llm-event");
        }
    }
}
