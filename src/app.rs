//! What Cicero remembers between a press of the hotkey and the text pasted back, and asking the agent.
//!
//! - in: the text captured by `hotkey`, and the wishes of the window from `commands`;
//! - out: an answer, as [`Event`]s;
//! - not here: the window and macOS. So `tests/` can run all of this with agents that are scripts.

use std::time::{Duration, Instant};

use agentmux::{AgentError, Agents, Event, Handle, Job, Prompt};
use parking_lot::Mutex;

use crate::choice::{Catalogue, Change, ChoiceError, Options};
use crate::config::{ConfigError, Store};
use crate::domain::{ActionError, CapturedText, QuickAction, check_actions};
use crate::platform::Pid;

/// The state of the program.
#[derive(Debug)]
pub struct App {
    agents: Agents,
    store: Store,
    catalogue: Catalogue,
    /// Where the text came from and will go back to.
    source: Mutex<Option<Pid>>,
    /// Waits for the window to fetch it. The window may still be loading when the hotkey fires, and
    /// would miss an event.
    captured: Mutex<Option<CapturedText>>,
    answer: Mutex<Option<Handle>>,
    last_summons: Mutex<Option<Instant>>,
    /// What went wrong at the start, for the user.
    problems: Mutex<Vec<String>>,
}

/// The actions were not saved.
#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    /// They cannot be told apart.
    #[error(transparent)]
    Action(#[from] ActionError),
    /// The file was not written.
    #[error(transparent)]
    Config(#[from] ConfigError),
}

impl App {
    /// Starts with these agents and settings.
    #[must_use]
    pub fn new(agents: Agents, store: Store) -> Self {
        let problems = store.mistake().map(str::to_owned).into_iter().collect();
        Self {
            agents,
            store,
            catalogue: Catalogue::default(),
            source: Mutex::default(),
            captured: Mutex::default(),
            answer: Mutex::default(),
            last_summons: Mutex::default(),
            problems: Mutex::new(problems),
        }
    }

    /// The settings.
    #[must_use]
    pub const fn store(&self) -> &Store {
        &self.store
    }

    /// What the user can choose in the header. Blocks while an agent lists its models.
    #[must_use]
    pub fn options(&self) -> Options {
        self.catalogue.options(&self.agents, &self.store)
    }

    /// Changes the agent, the model or the effort. Blocks like [`options`](Self::options).
    pub fn choose(&self, change: Change) -> Result<Options, ChoiceError> {
        self.catalogue.change(&self.agents, &self.store, change)?;
        Ok(self.options())
    }

    /// Keeps the user's quick actions, and no other setting: the rest may have changed in the header
    /// since the window read it.
    pub fn save_actions(&self, actions: Vec<QuickAction>) -> Result<(), SaveError> {
        check_actions(&actions)?;
        self.store.change(|config| config.actions = actions)?;
        Ok(())
    }

    /// Asks the agent of the settings. An answer that is still coming is stopped first.
    pub fn ask(
        &self,
        instruction: String,
        source: String,
        sink: impl Fn(Event) + Send + 'static,
    ) -> Result<(), AgentError> {
        let config = self.store.current();
        let job = Job {
            agent: config.agent,
            model: config.model,
            effort: config.effort,
            prompt: Prompt {
                system: config.system_prompt,
                instruction,
                source,
            },
        };
        let mut answer = self.answer.lock();
        if let Some(previous) = answer.take() {
            previous.cancel();
        }
        *answer = Some(self.agents.run(&job, sink)?);
        drop(answer);
        Ok(())
    }

    /// Stops the answer, if one is coming.
    pub fn stop(&self) {
        let answer = self.answer.lock().take();
        if let Some(answer) = answer {
            answer.cancel();
        }
    }

    /// Remembers what the hotkey found. The answer to the text before it is not needed any more.
    ///
    /// Without a source the one before stays: our own window was in front, and the text still goes back
    /// to where it came from.
    pub(crate) fn begin(&self, captured: CapturedText, source: Option<Pid>) {
        self.stop();
        if source.is_some() {
            *self.source.lock() = source;
        }
        *self.captured.lock() = Some(captured);
    }

    /// The captured text, once.
    pub(crate) fn take_captured(&self) -> Option<CapturedText> {
        self.captured.lock().take()
    }

    /// Where the text goes back to, once.
    pub(crate) fn take_source(&self) -> Option<Pid> {
        self.source.lock().take()
    }

    /// Gives the source back after a paste that failed, so that the user can try again.
    pub(crate) fn return_source(&self, pid: Pid) {
        *self.source.lock() = Some(pid);
    }

    /// Whether the hotkey counts. A held key fires again and again, and each time would press ⌘C.
    pub(crate) fn is_summoned(&self, pause: Duration) -> bool {
        let mut last = self.last_summons.lock();
        let counts = last.is_none_or(|last| last.elapsed() >= pause);
        if counts {
            *last = Some(Instant::now());
        }
        counts
    }

    /// Tells the user something when the window opens.
    pub(crate) fn add_problem(&self, problem: String) {
        self.problems.lock().push(problem);
    }

    pub(crate) fn problems(&self) -> Vec<String> {
        self.problems.lock().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open_at(folder.path().join("config.yml")).unwrap();
        App::new(Agents::in_folders(vec![]), store)
    }

    fn text(text: &str) -> CapturedText {
        CapturedText::choose(text.to_owned(), String::new())
    }

    #[test]
    fn the_captured_text_is_fetched_once() {
        let app = app();

        app.begin(text("a"), Some(7));

        assert_eq!(app.take_captured(), Some(text("a")));
        assert_eq!(app.take_captured(), None);
        assert_eq!(app.take_source(), Some(7));
        assert_eq!(app.take_source(), None);
    }

    #[test]
    fn the_hotkey_over_our_own_window_keeps_the_source() {
        let app = app();

        app.begin(text("a"), Some(7));
        app.begin(text("b"), None);

        assert_eq!(app.take_source(), Some(7));
    }

    #[test]
    fn a_held_hotkey_counts_once() {
        let app = app();

        assert!(app.is_summoned(Duration::from_secs(60)));
        assert!(!app.is_summoned(Duration::from_secs(60)));
        assert!(app.is_summoned(Duration::ZERO));
    }
}
