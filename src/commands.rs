//! What the window may ask for. Each command calls one thing and turns an error into a sentence.
//!
//! Tauri wants `async` here for what must not run on the thread that draws the window.

#![expect(
    clippy::unreachable,
    reason = "`tauri::command` writes it into every async command"
)]

use std::fmt::Display;
use std::sync::Arc;

use agentmux::Event;
use serde::Serialize;
use tauri::async_runtime::spawn_blocking;
use tauri::{Emitter as _, State, WebviewWindow};
use tracing::warn;

use crate::app::App;
use crate::choice::{Change, Options};
use crate::domain::{CapturedText, QuickAction};
use crate::platform::{self, Clipboard};

type Shared<'a> = State<'a, Arc<App>>;

/// An event of an answer, with the number the window gave to its question. The window drops the events
/// of a question it does not wait for any more.
#[derive(Debug, Clone, Serialize)]
struct Numbered {
    question: u64,
    #[serde(flatten)]
    event: Event,
}

/// The text captured last, once.
#[tauri::command]
pub(crate) async fn take_captured(app: Shared<'_>) -> Result<Option<CapturedText>, String> {
    Ok(app.take_captured())
}

/// What went wrong at the start.
#[tauri::command]
pub(crate) async fn get_problems(app: Shared<'_>) -> Result<Vec<String>, String> {
    Ok(app.problems())
}

#[tauri::command]
pub(crate) async fn get_actions(app: Shared<'_>) -> Result<Vec<QuickAction>, String> {
    Ok(app.store().current().actions)
}

#[tauri::command]
pub(crate) async fn save_actions(actions: Vec<QuickAction>, app: Shared<'_>) -> Result<(), String> {
    app.save_actions(actions).map_err(sentence)
}

#[tauri::command]
pub(crate) async fn get_options(app: Shared<'_>) -> Result<Options, String> {
    let app = Arc::clone(&app);
    spawn_blocking(move || app.options())
        .await
        .map_err(sentence)
}

#[tauri::command]
pub(crate) async fn choose(change: Change, app: Shared<'_>) -> Result<Options, String> {
    let app = Arc::clone(&app);
    spawn_blocking(move || app.choose(change))
        .await
        .map_err(sentence)?
        .map_err(sentence)
}

/// Asks the agent. The answer comes as `answer` events.
#[tauri::command]
pub(crate) async fn ask(
    instruction: String,
    source: String,
    question: u64,
    window: WebviewWindow,
    app: Shared<'_>,
) -> Result<(), String> {
    let sink = move |event| {
        if let Err(error) = window.emit("answer", Numbered { question, event }) {
            warn!(%error, "the window did not get a piece of the answer");
        }
    };
    app.ask(instruction, source, sink).map_err(sentence)
}

#[tauri::command]
pub(crate) async fn stop(app: Shared<'_>) -> Result<(), String> {
    app.stop();
    Ok(())
}

#[tauri::command]
pub(crate) async fn copy(text: String) -> Result<(), String> {
    Clipboard::system().set_text(&text).map_err(sentence)
}

/// Puts the answer in the place of the selection. When that fails, the window comes back with the
/// reason, and the user can try again.
#[tauri::command]
pub(crate) async fn paste(
    text: String,
    window: WebviewWindow,
    app: Shared<'_>,
) -> Result<(), String> {
    let Some(pid) = app.take_source() else {
        return Err(
            "There is no application to paste into. Copy the answer instead: ⌘⇧C".to_owned(),
        );
    };
    window.hide().map_err(sentence)?;
    let pasted = spawn_blocking(move || platform::replace(pid, &text)).await;
    let pasted = pasted
        .map_err(sentence)
        .and_then(|pasted| pasted.map_err(sentence));
    if pasted.is_err() {
        app.return_source(pid);
        window
            .show()
            .and_then(|()| window.set_focus())
            .map_err(sentence)?;
    }
    pasted
}

/// Closes the window and stops the answer.
#[tauri::command]
pub(crate) async fn close(window: WebviewWindow, app: Shared<'_>) -> Result<(), String> {
    dismiss(&window, &app).map_err(sentence)
}

/// Hides the window and brings back the application the text came from. Without the second step macOS
/// may keep us in front, and the next hotkey would read our own window.
pub(crate) fn dismiss(window: &WebviewWindow, app: &App) -> tauri::Result<()> {
    app.stop();
    window.hide()?;
    if let Some(pid) = app.take_source()
        && let Err(error) = platform::activate(pid)
    {
        warn!(%error, "cannot go back to the application before");
    }
    Ok(())
}

fn sentence(error: impl Display) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_number_stands_next_to_the_event() {
        let numbered = Numbered {
            question: 7,
            event: Event::Chunk {
                text: "hi".to_owned(),
            },
        };

        assert_eq!(
            serde_json::to_string(&numbered).unwrap(),
            r#"{"question":7,"type":"chunk","text":"hi"}"#
        );
    }
}
