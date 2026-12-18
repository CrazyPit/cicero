//! Cicero: select text anywhere on macOS, press a hotkey, and let a model rewrite it in its place.
//!
//! - in: the hotkey, and what the window in `dist/` asks for;
//! - out: text pasted into the application it came from;
//! - not here: talking to the agents, which is the `agentmux` crate.
//!
//! `architecture.toml` lists the modules from top to bottom. `docs/architecture.md` tells how they work
//! together and what Cicero promises.

mod app;
mod choice;
mod commands;
mod config;
mod domain;
mod hotkey;
mod logging;
mod platform;
mod startup;

// For the tests in `tests/`, which run everything but the window and macOS.
pub use app::{App, SaveError};
pub use choice::{AgentOption, Change, ChoiceError, Options};
pub use config::{Config, ConfigError, Store};
pub use domain::{ActionError, CapturedText, QuickAction, TextOrigin};
pub use startup::{StartError, run};
