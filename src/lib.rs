//! Cicero — a hotkey-driven text transformer for macOS.
//!
//! This crate is structured into four layers, dependencies flowing strictly
//! one way:
//!
//! ```text
//! ui  →  app  →  llm (future)
//!                platform
//! ```
//!
//! - [`domain`] — pure data types shared throughout the codebase.
//! - [`config`] — user-tunable YAML config loaded from `~/.cicero/`.
//! - [`platform`] — macOS-specific I/O: clipboard, synthetic keystrokes,
//!   frontmost-app tracking, selection capture, paste-back.
//! - [`app`] — in-memory state and orchestration of capture/paste sessions.
//! - [`ui`] — Tauri commands exposed to the HTML/JS frontend.
//!
//! Agent invocation (`claude`, `codex`, `cursor-agent`) lives in the
//! external [`agentmux`] crate; this binary is its only consumer for now.
//!
//! The library entry point is [`run`], which the binary's `main` simply
//! delegates to. Keeping the entry point inside the library means it stays
//! linkable from integration tests.

pub mod app;
pub mod config;
pub mod domain;
pub mod platform;
pub mod ui;

use std::sync::Arc;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tracing::{error, info, warn};

use crate::app::AppState;

/// Tauri label of the single window used by the prototype.
const MAIN_WINDOW: &str = "main";

/// Menu-item id for the "Quit" tray entry.
const MENU_ID_QUIT: &str = "quit";

/// Construct the default global hotkey: ⌃⌘ Space.
///
/// Chosen because it does not collide with the macOS defaults (Spotlight on
/// ⌘ Space, Siri on ⌥ Space, Window Switcher on ⌘ Tab) nor with Alfred's
/// usual ⌥ Space. The user will be able to override this once a settings
/// surface exists; for the prototype it is hard-coded.
fn default_hotkey() -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SUPER), Code::Space)
}

/// Run the Cicero application.
///
/// 1. Initialises tracing.
/// 2. Sets the macOS activation policy to "accessory" so Cicero does not
///    appear in the Dock.
/// 3. Builds the Tauri application: registers the global-shortcut plugin,
///    the menu-bar tray icon, and the [`ui`] command handlers.
/// 4. Intercepts the window close button so it hides rather than destroys
///    the window — Cicero stays alive in the menu bar between invocations.
/// 5. Hides the main window on startup so it only appears on hotkey.
/// 6. Registers the default hotkey.
/// 7. Enters the Tauri run loop, suppressing the implicit
///    "exit-when-last-window-closed" behaviour.
///
/// # Panics
/// Panics if the Tauri runtime fails to initialise or build the tray icon.
/// Both are treated as unrecoverable: they indicate a configuration or
/// build error that the user cannot work around at runtime.
#[allow(clippy::expect_used)] // unrecoverable startup failure; see # Panics
pub fn run() {
    init_tracing();
    set_accessory_activation_policy();

    let config = match config::load_or_init() {
        Ok(c) => {
            info!(
                actions = c.actions.len(),
                sys_len = c.system_prompt.len(),
                "loaded config from ~/.cicero/config.yml"
            );
            c
        }
        Err(err) => {
            // Treat a corrupt config as fatal: the system prompt is
            // load-bearing for paste-back hygiene. The user should fix
            // ~/.cicero/config.yml or delete it to restore defaults.
            error!(%err, "failed to load Cicero config; refusing to start");
            std::process::exit(2);
        }
    };

    let state = Arc::new(AppState::new(config));
    let state_for_handler = Arc::clone(&state);

    let app = tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed && *shortcut == default_hotkey() {
                        on_hotkey(app, &state_for_handler);
                    }
                })
                .build(),
        )
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            ui::take_pending_selection,
            ui::get_actions,
            ui::get_config,
            ui::update_config,
            ui::get_agent_options,
            ui::update_agent_settings,
            ui::submit_prompt,
            ui::cancel_generation,
            ui::paste_back,
            ui::cancel,
        ])
        .setup(|app| {
            install_tray_icon(app.handle())?;
            install_main_window(app.handle());
            app.global_shortcut().register(default_hotkey())?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Tauri runtime failed to build — unrecoverable");

    app.run(|_app, event| {
        if let RunEvent::ExitRequested { api, code, .. } = event {
            // A nil `code` means the OS / a window-close triggered the
            // exit. Cicero is a menu-bar app, so we stay running. An
            // explicit `code` (from the tray's Quit item or `app.exit`)
            // proceeds normally.
            if code.is_none() {
                api.prevent_exit();
            }
        }
    });
}

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("cicero=info,warn"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
}

fn install_tray_icon(app: &tauri::AppHandle) -> tauri::Result<()> {
    let quit = MenuItem::with_id(app, MENU_ID_QUIT, "Quit Cicero", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&quit])?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| {
            if event.id.as_ref() == MENU_ID_QUIT {
                app.exit(0);
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    } else {
        warn!("no default window icon available for tray");
    }

    let _ = builder.build(app)?;
    Ok(())
}

fn install_main_window(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        error!("main window '{MAIN_WINDOW}' missing at setup time");
        return;
    };

    let window_for_close = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            // Intercept the red "close" button: hide the window instead of
            // destroying it so the tray icon and hotkey keep working.
            api.prevent_close();
            if let Err(err) = window_for_close.hide() {
                error!(%err, "failed to hide main window on close request");
            }
        }
    });

    let _ = window.hide();
}

fn on_hotkey(app: &tauri::AppHandle, state: &Arc<AppState>) {
    let our_pid: i32 = std::process::id().try_into().unwrap_or(0);

    let Some(front) = platform::frontmost::current_app() else {
        warn!("hotkey fired but no frontmost application found");
        return;
    };

    info!(
        our_pid,
        front_pid = front.pid,
        front_name = %front.name,
        "hotkey fired"
    );

    if front.pid == our_pid {
        warn!(
            "Cicero itself is frontmost — ⌘C will go to our own (empty) window. \
             Click into the source app and try again."
        );
    }

    let selection = match platform::capture::capture_selection() {
        Ok(text) => text,
        Err(err) => {
            error!(%err, "failed to capture selection; opening window empty");
            String::new()
        }
    };

    state.set_source_pid(front.pid);
    state.set_pending_selection(selection);

    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        error!("main window '{MAIN_WINDOW}' not found at hotkey time");
        return;
    };

    if let Err(err) = window.show() {
        error!(%err, "failed to show main window");
    }
    if let Err(err) = window.set_focus() {
        error!(%err, "failed to focus main window");
    }
    // Notify the frontend that a new selection is ready; the JS will pull
    // it via `take_pending_selection`. We deliberately do not pass the
    // payload here — pull-style avoids the race where the WebView's event
    // listener has not yet attached when `emit` fires.
    if let Err(err) = window.emit("selection-ready", ()) {
        error!(%err, "failed to emit selection-ready event");
    }
}

#[cfg(target_os = "macos")]
fn set_accessory_activation_policy() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    let Some(mtm) = MainThreadMarker::new() else {
        // `run` is called from `main` which is on the main thread; this
        // branch should be unreachable. If hit, log and fall through —
        // missing the activation-policy call is non-fatal (Dock icon will
        // simply remain visible).
        error!("set_accessory_activation_policy called off the main thread");
        return;
    };

    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
}
