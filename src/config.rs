//! The user's settings: `~/.cicero/config.yml`.
//!
//! The file is the user's. It is made once from the one in this program, and written again only when the
//! user changes something in the window. Comments in it are lost then, because it is written anew.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use agentmux::AgentKind;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::domain::QuickAction;

/// What a new user starts with.
const BUNDLED: &str = include_str!("../config/default.yml");

/// The settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    /// Who answers.
    #[serde(default)]
    pub agent: AgentKind,
    /// The id of one of the agent's models.
    #[serde(default = "first_model")]
    pub model: String,
    /// How hard the model thinks. Without it the agent decides.
    #[serde(default)]
    pub effort: Option<String>,
    /// What the model is told before every instruction.
    pub system_prompt: String,
    /// The keys that open the window, such as `ctrl+super+space`.
    #[serde(default = "first_hotkey")]
    pub hotkey: String,
    /// Whether the window goes away when the user clicks elsewhere.
    #[serde(default)]
    pub hide_on_blur: bool,
    /// The user's instructions, in the order of the buttons.
    pub actions: Vec<QuickAction>,
}

/// Settings files of the first version have no model.
fn first_model() -> String {
    "opus".to_owned()
}

/// Spotlight has ⌘Space, Siri and Alfred have ⌥Space.
fn first_hotkey() -> String {
    "ctrl+super+space".to_owned()
}

/// The settings could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The system does not say where the user's home is.
    #[error("there is no home folder")]
    NoHome,
    /// The file or its folder cannot be read or written.
    #[error("{path}: {source}")]
    File {
        /// Which one.
        path: PathBuf,
        /// What the system said.
        source: io::Error,
    },
    /// The file is not what we expect. The user has edited it.
    #[error("{path} has a mistake: {source}")]
    Content {
        /// Which one.
        path: PathBuf,
        /// Where the mistake is.
        source: serde_norway::Error,
    },
    /// The file has a mistake, and writing it would throw away what the user wrote.
    #[error("not saved: correct {0} first, then start Cicero again")]
    WouldOverwrite(PathBuf),
}

/// The settings in use, and their file.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    config: Mutex<Config>,
    mistake: Option<String>,
}

impl Store {
    /// Opens `~/.cicero/config.yml`.
    pub fn open() -> Result<Self, ConfigError> {
        Self::open_at(folder()?.join("config.yml"))
    }

    /// Opens this file, and makes it when there is none.
    ///
    /// With a mistake in the file Cicero runs on the settings it came with and leaves the file alone.
    /// It has no Dock icon and no terminal, so a program that ends would just seem not to start.
    pub fn open_at(path: PathBuf) -> Result<Self, ConfigError> {
        if !path.exists() {
            write(&path, BUNDLED)?;
        }
        let text = fs::read_to_string(&path).map_err(|source| ConfigError::File {
            path: path.clone(),
            source,
        })?;
        let (config, mistake) = match parse(&path, &text) {
            Ok(config) => (config, None),
            Err(error) => (parse(&path, BUNDLED)?, Some(error.to_string())),
        };
        Ok(Self {
            path,
            config: Mutex::new(config),
            mistake,
        })
    }

    /// The mistake in the file, for the user.
    #[must_use]
    pub fn mistake(&self) -> Option<&str> {
        self.mistake.as_deref()
    }

    /// The settings as they are now.
    #[must_use]
    pub fn current(&self) -> Config {
        self.config.lock().clone()
    }

    /// Changes settings, in the file first. When that fails, nothing has changed.
    ///
    /// One change waits for another, so that none is lost.
    pub fn change(&self, change: impl FnOnce(&mut Config)) -> Result<(), ConfigError> {
        let mut config = self.config.lock();
        let mut changed = config.clone();
        change(&mut changed);
        if changed == *config {
            return Ok(());
        }
        if self.mistake.is_some() {
            return Err(ConfigError::WouldOverwrite(self.path.clone()));
        }
        let text = serde_norway::to_string(&changed).map_err(|source| ConfigError::Content {
            path: self.path.clone(),
            source,
        })?;
        write(&self.path, &text)?;
        *config = changed;
        drop(config);
        Ok(())
    }
}

/// `~/.cicero`, where everything of ours is.
pub(crate) fn folder() -> Result<PathBuf, ConfigError> {
    let path = std::env::home_dir()
        .ok_or(ConfigError::NoHome)?
        .join(".cicero");
    fs::create_dir_all(&path).map_err(|source| ConfigError::File {
        path: path.clone(),
        source,
    })?;
    Ok(path)
}

fn parse(path: &Path, text: &str) -> Result<Config, ConfigError> {
    serde_norway::from_str(text).map_err(|source| ConfigError::Content {
        path: path.to_owned(),
        source,
    })
}

/// Writes next to the file and renames. So there is a whole file at any moment, the old or the new one.
fn write(path: &Path, text: &str) -> Result<(), ConfigError> {
    let draft = path.with_extension("yml.tmp");
    let written = fs::write(&draft, text).and_then(|()| fs::rename(&draft, path));
    written.map_err(|source| ConfigError::File {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use tempfile::TempDir;

    use super::*;
    use crate::domain::check_actions;

    fn store(text: &str) -> (TempDir, PathBuf, Store) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("config.yml");
        fs::write(&path, text).unwrap();
        let store = Store::open_at(path.clone()).unwrap();
        (folder, path, store)
    }

    #[test]
    fn a_new_user_gets_the_bundled_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("config.yml");

        let store = Store::open_at(path.clone()).unwrap();

        assert_eq!(store.mistake(), None);
        assert_eq!(fs::read_to_string(path).unwrap(), BUNDLED);
        let ids: Vec<_> = store
            .current()
            .actions
            .into_iter()
            .map(|action| action.id)
            .collect();
        assert_eq!(
            ids,
            [
                "en", "ru", "fix", "pro", "short", "bullets", "casual", "reply"
            ]
        );
        assert_eq!(check_actions(&store.current().actions), Ok(()));
    }

    #[test]
    fn a_file_of_the_first_version_is_understood() {
        let (_folder, _path, store) = store("system_prompt: x\nactions: []\n");

        let expected = Config {
            agent: AgentKind::Claude,
            model: "opus".to_owned(),
            effort: None,
            system_prompt: "x".to_owned(),
            hotkey: "ctrl+super+space".to_owned(),
            hide_on_blur: false,
            actions: vec![],
        };
        assert_eq!(store.current(), expected);
    }

    #[test]
    fn a_change_is_there_after_a_restart() {
        let (_folder, path, store) = store("system_prompt: x\nactions: []\n");

        store
            .change(|config| config.agent = AgentKind::Grok)
            .unwrap();

        assert_eq!(store.current().agent, AgentKind::Grok);
        assert_eq!(Store::open_at(path).unwrap().current(), store.current());
    }

    #[test]
    fn a_file_with_a_mistake_is_left_alone() {
        let wrong = "system_prompt: [\n";
        let (_folder, path, store) = store(wrong);

        let refused = store.change(|config| config.hide_on_blur = true);

        assert!(
            store
                .mistake()
                .unwrap()
                .contains("config.yml has a mistake")
        );
        assert!(matches!(refused, Err(ConfigError::WouldOverwrite(_))));
        assert!(!store.current().hide_on_blur);
        assert_eq!(store.current().actions.len(), 8);
        assert_eq!(fs::read_to_string(path).unwrap(), wrong);
    }

    #[test]
    fn a_change_that_cannot_be_written_did_not_happen() {
        let (folder, _path, store) = store("system_prompt: x\nactions: []\n");
        folder.close().unwrap();

        let failed = store.change(|config| config.model = "haiku".to_owned());

        assert!(matches!(failed, Err(ConfigError::File { .. })));
        assert_eq!(store.current().model, "opus");
    }

    proptest! {
        #[test]
        fn whatever_the_user_types_is_there_after_a_restart(
            texts in proptest::collection::vec(any::<String>(), 6),
            effort in proptest::option::of(any::<String>()),
        ) {
            let action = QuickAction { id: texts[0].clone(), name: texts[1].clone(), prompt: texts[2].clone() };
            let config = Config {
                agent: AgentKind::Codex,
                model: texts[3].clone(),
                effort,
                system_prompt: texts[4].clone(),
                hotkey: texts[5].clone(),
                hide_on_blur: true,
                actions: vec![action],
            };
            let text = serde_norway::to_string(&config).unwrap();
            prop_assert_eq!(parse(Path::new("x"), &text).unwrap(), config);
        }
    }
}
