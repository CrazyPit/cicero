//! The hotkey: it reads the selection and opens the window.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Emitter as _, Manager as _};
use tauri_plugin_global_shortcut::{GlobalShortcutExt as _, Shortcut};
use tracing::{info, warn};

use crate::app::App;
use crate::domain::CapturedText;
use crate::platform::{self, Clipboard};

/// The name of our only window, as in `tauri.conf.json`.
pub(crate) const WINDOW: &str = "main";

/// Shorter than anybody presses twice on purpose.
const PAUSE: Duration = Duration::from_millis(250);

/// Reserves the keys of the settings. When that fails, Cicero runs without them and says so.
pub(crate) fn register(handle: &AppHandle, app: &App) {
    let keys = app.store().current().hotkey;
    let registered = keys
        .parse::<Shortcut>()
        .map_err(|error| error.to_string())
        .and_then(|keys| {
            handle
                .global_shortcut()
                .register(keys)
                .map_err(|error| error.to_string())
        });
    if let Err(error) = registered {
        warn!(%error, "no hotkey");
        app.add_problem(format!("The hotkey “{keys}” does not work: {error}"));
    }
}

/// The user pressed the hotkey.
pub(crate) fn fired(handle: &AppHandle, app: &Arc<App>) {
    if !app.is_summoned(PAUSE) {
        return;
    }
    let (handle, app) = (handle.clone(), Arc::clone(app));
    // Reading the selection takes up to a second, and this is the thread that draws the window.
    let thread = thread::Builder::new().name("hotkey".to_owned());
    if let Err(error) = thread.spawn(move || summon(&handle, &app)) {
        warn!(%error, "cannot read the selection");
    }
}

fn summon(handle: &AppHandle, app: &App) {
    let front = platform::current_app().filter(|front| front.pid != platform::own_pid());
    // Without another application in front there is nothing to press ⌘C in.
    let selection = front
        .as_ref()
        .map_or_else(|| Ok(String::new()), |_front| platform::capture());
    let problem = selection.as_ref().err().map(ToString::to_string);
    let clipboard = Clipboard::system().text();
    let captured = CapturedText {
        problem,
        ..CapturedText::choose(selection.unwrap_or_default(), clipboard)
    };
    info!(
        application = front.as_ref().map(|front| front.name.as_str()),
        origin = ?captured.origin,
        bytes = captured.text.len(),
        problem = captured.problem,
        "summoned"
    );
    app.begin(captured, front.map(|front| front.pid));
    show(handle);
}

/// Opens the window, which then fetches the captured text.
pub(crate) fn show(handle: &AppHandle) {
    let Some(window) = handle.get_webview_window(WINDOW) else {
        warn!("the window is gone");
        return;
    };
    let shown = window
        .show()
        .and_then(|()| window.set_focus())
        .and_then(|()| window.emit("selection-ready", ()));
    if let Err(error) = shown {
        warn!(%error, "cannot show the window");
    }
}
