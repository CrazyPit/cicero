//! User configuration: system prompt + quick-action library.
//!
//! Loaded from `~/.cicero/config.yml`. On first launch the file does not
//! exist; we materialise it from a copy bundled at build time via
//! [`include_str!`] and read from there on every subsequent launch. The
//! user is expected to edit the file directly — there is no settings UI
//! yet, and even when there is, the YAML file remains the source of truth.
//!
//! This module deliberately keeps zero global state: callers pass the
//! resolved [`Config`] downward instead of looking it up from a thread-
//! local or static. That keeps the load path testable and removes any
//! ambiguity about when the file is read (answer: exactly once, at
//! startup, in [`crate::run`]).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use agentmux::AgentKind;

use crate::domain::QuickAction;

/// Bundled default config copied to the user's home directory on first
/// launch. Living in the binary means the prototype does not need an
/// install step.
const DEFAULT_CONFIG_YAML: &str = include_str!("../config/default.yml");

/// Directory inside `$HOME` where Cicero stores its config.
const CONFIG_DIR_NAME: &str = ".cicero";

/// File name for the user-editable config.
const CONFIG_FILE_NAME: &str = "config.yml";

/// User-tunable configuration loaded from `~/.cicero/config.yml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Console agent Cicero shells out to. Defaults to Claude for backward
    /// compatibility with the original prototype config.
    #[serde(default)]
    pub agent: AgentKind,
    /// Model identifier passed to the chosen agent. The set of valid
    /// strings is per-agent; see [`AgentKind::models`].
    #[serde(default = "default_model")]
    pub model: String,
    /// Effort / reasoning level. `None` means "use the agent's default",
    /// and is required for agents that have no effort concept (Cursor).
    #[serde(default)]
    pub effort: Option<String>,
    /// Sent as the LLM's system prompt before every transformation.
    pub system_prompt: String,
    /// All configured quick actions, in display order. The first nine
    /// get ⌘1–⌘9 keyboard bindings; the rest are mouse-only.
    pub actions: Vec<QuickAction>,
}

fn default_model() -> String {
    AgentKind::default().default_model().to_owned()
}

impl Config {
    /// Serialize this config back to `~/.cicero/config.yml`.
    ///
    /// User comments in the file are **not** preserved — the YAML is
    /// regenerated from the in-memory representation. The bundled default
    /// (with its comment explanations) is no longer relevant once the
    /// user has customised the file.
    ///
    /// # Errors
    /// Returns [`ConfigError::NoHome`], [`ConfigError::Io`], or
    /// [`ConfigError::Serialize`] depending on which step fails.
    pub fn save(&self) -> Result<(), ConfigError> {
        let path = config_path()?;
        let yaml = serde_norway::to_string(self).map_err(|source| ConfigError::Serialize {
            path: path.clone(),
            source,
        })?;
        fs::write(&path, yaml).map_err(|source| ConfigError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(())
    }
}

/// Errors that can occur while resolving or parsing the config.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// `dirs::home_dir()` returned `None` — the host has no `$HOME`.
    #[error("could not determine the user's home directory")]
    NoHome,
    /// Filesystem operation failed (create dir, read file, write file).
    #[error("filesystem error at {path}: {source}")]
    Io {
        /// Path the operation was attempted against.
        path: PathBuf,
        /// Underlying OS error.
        #[source]
        source: std::io::Error,
    },
    /// `~/.cicero/config.yml` exists but is not valid YAML or does not
    /// match the [`Config`] schema.
    #[error("invalid YAML in {path}: {source}")]
    Parse {
        /// Path the parse was attempted against.
        path: PathBuf,
        /// Underlying serde error.
        #[source]
        source: serde_norway::Error,
    },
    /// Could not serialise the in-memory `Config` to YAML.
    #[error("failed to serialise config for {path}: {source}")]
    Serialize {
        /// Target path of the (attempted) write.
        path: PathBuf,
        /// Underlying serde error.
        #[source]
        source: serde_norway::Error,
    },
}

/// Resolve the path to the user's config file, creating the parent
/// directory if needed.
///
/// # Errors
/// Returns [`ConfigError::NoHome`] if `$HOME` cannot be determined, or
/// [`ConfigError::Io`] if the config directory cannot be created.
pub fn config_path() -> Result<PathBuf, ConfigError> {
    let home = dirs::home_dir().ok_or(ConfigError::NoHome)?;
    let dir = home.join(CONFIG_DIR_NAME);
    fs::create_dir_all(&dir).map_err(|source| ConfigError::Io {
        path: dir.clone(),
        source,
    })?;
    Ok(dir.join(CONFIG_FILE_NAME))
}

/// Load `~/.cicero/config.yml`, materialising the bundled default on
/// first launch.
///
/// # Errors
/// Surfaces filesystem and parse errors via [`ConfigError`]. The caller
/// (typically [`crate::run`]) should treat a load failure as fatal — the
/// app cannot function without a system prompt.
pub fn load_or_init() -> Result<Config, ConfigError> {
    let path = config_path()?;
    if !path.exists() {
        write_default(&path)?;
    }
    parse(&path)
}

fn write_default(path: &Path) -> Result<(), ConfigError> {
    fs::write(path, DEFAULT_CONFIG_YAML).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn parse(path: &Path) -> Result<Config, ConfigError> {
    let raw = fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    serde_norway::from_str(&raw).map_err(|source| ConfigError::Parse {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn bundled_default_parses_into_config() {
        let cfg: Config = serde_norway::from_str(DEFAULT_CONFIG_YAML)
            .expect("bundled default must parse cleanly");
        assert!(!cfg.system_prompt.trim().is_empty());
        assert!(
            cfg.actions.len() >= 5,
            "default must define at least five actions"
        );
        // Sanity-check the leading ids match the design canvas.
        let ids: Vec<&str> = cfg.actions.iter().take(5).map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["en", "ru", "fix", "pro", "short"]);
    }

    #[test]
    fn parse_error_surfaces_path() {
        let dir = std::env::temp_dir().join("cicero-config-test");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bad.yml");
        fs::write(&path, "this: is: not: valid:\nyaml: [").unwrap();
        let err = parse(&path).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("bad.yml"),
            "error should mention path; got: {msg}"
        );
    }
}
