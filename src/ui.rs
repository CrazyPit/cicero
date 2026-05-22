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

use serde::Serialize;

use crate::app::AppState;
use crate::config::Config;
use crate::domain::{AgentKind, QuickAction};
use crate::llm::{LlmEvent, LlmRequest, LlmSink, build_provider, codex_cli, cursor_cli};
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

/// Static metadata describing the currently selected agent — the labels,
/// model list, and effort list that the header pickers render from.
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
    pub models: Vec<ModelEntry>,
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

/// One row in the model picker. `id` is what we pass to the CLI; `label`
/// is what the user sees (identical for Claude/Codex since their model
/// ids are already short; different for Cursor).
#[derive(Debug, Clone, Serialize)]
pub struct ModelEntry {
    /// Identifier passed to the CLI's `--model`.
    pub id: String,
    /// Human-readable label.
    pub label: String,
}

/// Return the header-picker metadata for the current config.
///
/// For Cursor, fetches the live model list via `cursor-agent models`
/// (cached after the first successful call). For Claude and Codex,
/// returns the curated hard-coded list.
///
/// # Errors
/// Infallible from the user's perspective — if the Cursor model fetch
/// fails (e.g. the user is not logged in), we transparently fall back to
/// the small built-in list.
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

fn resolve_models(agent: AgentKind, state: &Arc<AppState>) -> Vec<ModelEntry> {
    match agent {
        AgentKind::Claude => agent
            .models()
            .iter()
            .map(|id| ModelEntry {
                id: (*id).to_owned(),
                label: (*id).to_owned(),
            })
            .collect(),
        AgentKind::Codex => codex_cli::list_supported_models()
            .into_iter()
            .map(|id| ModelEntry {
                id: id.to_owned(),
                label: id.to_owned(),
            })
            .collect(),
        AgentKind::Cursor => resolve_cursor_models(state),
    }
}

fn resolve_cursor_models(state: &Arc<AppState>) -> Vec<ModelEntry> {
    if let Some(cached) = state.cached_cursor_models() {
        return cached
            .into_iter()
            .map(|m| ModelEntry {
                id: m.id,
                label: m.label,
            })
            .collect();
    }
    match cursor_cli::list_models() {
        Ok(models) if !models.is_empty() => {
            state.set_cursor_models(models.clone());
            models
                .into_iter()
                .map(|m| ModelEntry {
                    id: m.id,
                    label: m.label,
                })
                .collect()
        }
        Ok(_) => {
            warn!("cursor-agent models returned empty list — falling back to built-ins");
            fallback_cursor_models()
        }
        Err(err) => {
            warn!(%err, "cursor-agent models failed — falling back to built-ins");
            fallback_cursor_models()
        }
    }
}

fn fallback_cursor_models() -> Vec<ModelEntry> {
    AgentKind::Cursor
        .models()
        .iter()
        .map(|id| ModelEntry {
            id: (*id).to_owned(),
            label: (*id).to_owned(),
        })
        .collect()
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
            // Reset dependent fields when the agent itself changes. For
            // Cursor we prefer the first live model (claude-4.5-sonnet,
            // sonnet-4.5-thinking, …) over the tiny fallback list.
            cfg.model = match new_agent {
                AgentKind::Cursor => first_cursor_model(&state),
                AgentKind::Codex => codex_cli::list_supported_models()
                    .first()
                    .map_or_else(|| new_agent.default_model().to_owned(), |m| (*m).to_owned()),
                AgentKind::Claude => new_agent.default_model().to_owned(),
            };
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

fn first_cursor_model(state: &Arc<AppState>) -> String {
    if let Some(cached) = state.cached_cursor_models()
        && let Some(first) = cached.first()
    {
        return first.id.clone();
    }
    match cursor_cli::list_models() {
        Ok(models) if !models.is_empty() => {
            state.set_cursor_models(models.clone());
            models[0].id.clone()
        }
        _ => AgentKind::Cursor.default_model().to_owned(),
    }
}

fn is_model_allowed(agent: AgentKind, candidate: &str, state: &Arc<AppState>) -> bool {
    match agent {
        AgentKind::Claude => agent.models().contains(&candidate),
        AgentKind::Codex => codex_cli::list_supported_models().contains(&candidate),
        AgentKind::Cursor => {
            if let Some(cached) = state.cached_cursor_models() {
                cached.iter().any(|m| m.id == candidate)
            } else {
                // Without a live list we accept whatever the UI sent — it
                // came from the picker we rendered.
                true
            }
        }
    }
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
    let cfg = state.snapshot_config();
    let request = LlmRequest {
        system_prompt: cfg.system_prompt,
        instruction,
        source,
    };
    let sink = Box::new(TauriEventSink::new(app));
    let provider = build_provider(cfg.agent, cfg.model, cfg.effort);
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
