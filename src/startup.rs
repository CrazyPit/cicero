//! Puts the program together: the settings, the hotkey, the icon in the menu bar and the window.

use std::sync::Arc;

use agentmux::Agents;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager as _, RunEvent, WindowEvent};
use tauri_plugin_global_shortcut::ShortcutState;
use tracing::{error, warn};

use crate::app::App;
use crate::config::{ConfigError, Store};
use crate::hotkey::{self, WINDOW};
use crate::{commands, logging, platform};

const OPEN: &str = "open";
const QUIT: &str = "quit";

/// Cicero did not start.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// There is no settings file and none can be made.
    #[error("no settings: {0}")]
    Config(#[from] ConfigError),
    /// The window or the icon could not be made.
    #[error("no window: {0}")]
    Window(#[from] tauri::Error),
}

/// Runs until the user quits.
pub fn run() -> Result<(), StartError> {
    logging::start();
    let started = start();
    if let Err(error) = &started {
        error!(%error, "cannot start");
    }
    started
}

fn start() -> Result<(), StartError> {
    stay_out_of_the_dock();
    let app = Arc::new(App::new(Agents::discover(), Store::open()?));
    let for_hotkey = Arc::clone(&app);
    let hotkey =
        tauri_plugin_global_shortcut::Builder::new().with_handler(move |handle, _keys, event| {
            if event.state() == ShortcutState::Pressed {
                hotkey::fired(handle, &for_hotkey);
            }
        });
    let for_setup = Arc::clone(&app);
    #[expect(
        clippy::disallowed_methods,
        reason = "the macro writes it, for resources it cannot read"
    )]
    let context = tauri::generate_context!();
    let tauri = tauri::Builder::default()
        .plugin(hotkey.build())
        .manage(Arc::clone(&app))
        .invoke_handler(tauri::generate_handler![
            commands::take_captured,
            commands::get_problems,
            commands::get_actions,
            commands::save_actions,
            commands::get_options,
            commands::choose,
            commands::ask,
            commands::stop,
            commands::copy,
            commands::paste,
            commands::close,
        ])
        .setup(move |tauri| {
            set_up(tauri.handle(), &for_setup)?;
            Ok(())
        })
        .build(context)?;
    tauri.run(move |_handle, event| {
        // Without a code it is the last window that closed. We stay in the menu bar.
        if let RunEvent::ExitRequested {
            api, code: None, ..
        } = &event
        {
            api.prevent_exit();
        }
        // An agent is a program of its own and would go on without us.
        if matches!(event, RunEvent::Exit) {
            app.stop();
        }
    });
    Ok(())
}

fn set_up(handle: &AppHandle, app: &Arc<App>) -> tauri::Result<()> {
    add_icon(handle)?;
    watch_window(handle, app);
    hotkey::register(handle, app);
    if !platform::may_press_keys() {
        platform::ask_for_permission();
        app.add_problem(platform::PlatformError::NotAllowed.to_string());
    }
    // Nobody looks at the log of a program in the menu bar. So the window says what is wrong.
    if !app.problems().is_empty() {
        hotkey::show(handle);
    }
    Ok(())
}

fn add_icon(handle: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(handle, OPEN, "Open Cicero", true, None::<&str>)?;
    let quit = MenuItem::with_id(handle, QUIT, "Quit Cicero", true, None::<&str>)?;
    // A shape without colours: macOS draws it black or white, whichever the menu bar needs.
    let icon = TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray.png"))
        .menu(&Menu::with_items(handle, &[&open, &quit])?)
        .show_menu_on_left_click(true)
        .on_menu_event(|handle, event| match event.id.as_ref() {
            OPEN => hotkey::show(handle),
            QUIT => handle.exit(0),
            _ => {}
        });
    icon.build(handle)?;
    Ok(())
}

fn watch_window(handle: &AppHandle, app: &Arc<App>) {
    let Some(window) = handle.get_webview_window(WINDOW) else {
        error!("there is no window");
        return;
    };
    let (watched, app) = (window.clone(), Arc::clone(app));
    window.on_window_event(move |event| {
        let done = if let WindowEvent::CloseRequested { api, .. } = event {
            // The red button does what Esc does. A closed window could not be opened again.
            api.prevent_close();
            commands::dismiss(&watched, &app)
        } else if matches!(event, WindowEvent::Focused(false)) && app.store().current().hide_on_blur
        {
            watched.hide()
        } else {
            Ok(())
        };
        if let Err(error) = done {
            warn!(%error, "cannot hide the window");
        }
    });
}

fn stay_out_of_the_dock() {
    // `main` calls us, so this is the main thread. If not, there is an icon in the Dock and no harm.
    if let Some(main_thread) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main_thread)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    }
}
