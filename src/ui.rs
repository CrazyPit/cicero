//! Tauri commands exposed to the frontend.
//!
//! These are the only Rust entry points the HTML/JS UI is allowed to call.
//! Each command is a thin glue function: pulls dependencies out of the
//! Tauri state container, delegates to the right platform call or
//! [`agentmux`] entry point, and converts errors into plain strings so
//! the frontend can `await invoke(...).catch(...)`.

#![allow(clippy::needless_pass_by_value)] // Tauri commands receive State, Window, AppHandle by value

use std::sync::Arc;

use agentmux::{AgentKind, Event as AgentEvent, Model as AgentModel, Request as AgentRequest, Sink};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tracing::{debug, error, warn};

use crate::app::AppState;
use crate::config::Config;
use crate::domain::QuickAction;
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

/// Header-picker metadata describing the currently selected agent — its
/// label, model list, and effort list. The JS frontend renders the three
/// dropdowns from this struct.
#[derive(Debug, Serialize)]
pub struct AgentOptions {
    /// Stable agent id (`"claude"`/`"codex"`/`"cursor"`).
    pub agent: &'static str,
    /// Currently selected model.
    pub model: String,
    /// Currently selected effort, or `None` if the agent has no effort.
    pub effort: Option<String>,
    /// All known agent ids, in display order.
    pub agents: Vec<AgentEntry>,
    /// Available models for the *currently selected* agent.
    pub models: Vec<AgentModel>,
    /// Available efforts for the *currently selected* agent. Empty when
    /// the agent has no effort concept (Cursor).
    pub efforts: Vec<&'static str>,
}

/// One row in the agent picker.
#[derive(Debug, Serialize)]
pub struct AgentEntry {
    /// Stable agent id.
    pub id: &'static str,
    /// Human-readable label.
    pub name: &'static str,
}

/// Return the header-picker metadata for the current config.
///
/// For Cursor the model list is fetched live via `cursor-agent models`
/// (cached after the first successful call). For Claude and Codex the
/// list comes straight from [`agentmux::AgentKind::models`].
///
/// # Errors
/// Infallible from the user's perspective — if a model fetch fails
/// (e.g. Cursor not logged in) the library returns its built-in fallback
/// list.
#[tauri::command]
pub async fn get_agent_options(state: State<'_, Arc<AppState>>) -> Result<AgentOptions, String> {
    let cfg = state.snapshot_config();
    let agent = cfg.agent;
    let agents = AgentKind::all()
        .iter()
        .map(|a| AgentEntry {
            id: a.id(),
            name: a.display_name(),
        })
        .collect();
    let models = resolve_models(agent, &state);
    Ok(AgentOptions {
        agent: agent.id(),
        model: cfg.model,
        effort: cfg.effort,
        agents,
        models,
        efforts: agent.efforts().to_vec(),
    })
}

fn resolve_models(agent: AgentKind, state: &Arc<AppState>) -> Vec<AgentModel> {
    match agent {
        AgentKind::Claude | AgentKind::Codex => agent.models(),
        AgentKind::Cursor => resolve_cursor_models(state),
    }
}

fn resolve_cursor_models(state: &Arc<AppState>) -> Vec<AgentModel> {
    if let Some(cached) = state.cached_cursor_models() {
        return cached;
    }
    let fresh = AgentKind::Cursor.models();
    if !fresh.is_empty() {
        state.set_cursor_models(fresh.clone());
    }
    fresh
}

/// Update one or more of agent / model / effort. Unspecified fields are
/// left at their current values. Switching the agent resets the model
/// (and effort) to that agent's defaults so we never carry an
/// incompatible model name across agents.
///
/// # Errors
/// Returns a stringified error if the new config cannot be persisted.
#[tauri::command]
pub async fn update_agent_settings(
    agent: Option<String>,
    model: Option<String>,
    effort: Option<String>,
    state: State<'_, Arc<AppState>>,
) -> Result<AgentOptions, String> {
    let mut cfg = state.snapshot_config();

    if let Some(a_str) = agent {
        let new_agent = parse_agent(&a_str)?;
        if new_agent != cfg.agent {
            cfg.agent = new_agent;
            // Reset dependent fields when the agent itself changes — for
            // Cursor we prefer the first entry of the live model list
            // over the small fallback.
            cfg.model = first_model_for(new_agent, &state);
            cfg.effort = new_agent.default_effort().map(str::to_owned);
        }
    }

    if let Some(m) = model
        && is_model_allowed(cfg.agent, &m, &state)
    {
        cfg.model = m;
    }

    if let Some(e) = effort {
        if cfg.agent.supports_effort() && cfg.agent.efforts().contains(&e.as_str()) {
            cfg.effort = Some(e);
        } else if !cfg.agent.supports_effort() {
            cfg.effort = None;
        }
    }

    cfg.save().map_err(|e| e.to_string())?;
    state.replace_config(cfg);
    get_agent_options(state).await
}

fn parse_agent(s: &str) -> Result<AgentKind, String> {
    match s {
        "claude" => Ok(AgentKind::Claude),
        "codex" => Ok(AgentKind::Codex),
        "cursor" => Ok(AgentKind::Cursor),
        other => Err(format!("unknown agent: {other}")),
    }
}

fn first_model_for(agent: AgentKind, state: &Arc<AppState>) -> String {
    let models = match agent {
        AgentKind::Cursor => resolve_cursor_models(state),
        AgentKind::Claude | AgentKind::Codex => agent.models(),
    };
    models
        .into_iter()
        .next()
        .map_or_else(|| agent.default_model().to_owned(), |m| m.id)
}

fn is_model_allowed(agent: AgentKind, candidate: &str, state: &Arc<AppState>) -> bool {
    let models = match agent {
        AgentKind::Claude | AgentKind::Codex => agent.models(),
        AgentKind::Cursor => match state.cached_cursor_models() {
            Some(cached) => cached,
            // Without a live list we accept whatever the UI sent — it
            // came from the picker we rendered.
            None => return true,
        },
    };
    models.iter().any(|m| m.id == candidate)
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
/// [`agentmux::Event`]-shaped JSON; the frontend listens and appends
/// `Chunk` texts to the Output pane.
///
/// # Errors
/// Returns a plain-string error only if the call cannot be dispatched.
/// Provider-side failures arrive asynchronously as `Event::Error`.
#[tauri::command]
pub async fn submit_prompt(
    source: String,
    instruction: String,
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    let cfg = state.snapshot_config();
    let request = AgentRequest {
        system_prompt: cfg.system_prompt,
        instruction,
        source,
    };
    let sink = Box::new(TauriEventSink::new(app));
    let handle = agentmux::run(cfg.agent, cfg.model, cfg.effort, request, sink);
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

/// `agentmux::Sink` that forwards every event to the frontend's main
/// window. We deliberately go through the [`WebviewWindow`] rather than
/// [`AppHandle::emit`]: in Tauri 2 the latter only reaches Rust-side
/// listeners, while `window.emit` is what `__TAURI__.event.listen` in JS
/// is wired to.
struct TauriEventSink {
    app: AppHandle,
}

impl TauriEventSink {
    fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl Sink for TauriEventSink {
    fn emit(&self, event: AgentEvent) {
        let Some(window) = self.app.get_webview_window(MAIN_WINDOW) else {
            error!("main window missing when emitting llm-event");
            return;
        };
        if let Err(err) = window.emit("llm-event", &event) {
            error!(%err, "failed to emit llm-event");
        } else if let AgentEvent::Chunk { text } = &event {
            debug!(len = text.len(), "emitted chunk");
        } else {
            debug!(?event, "emitted terminal llm-event");
        }
    }
}
