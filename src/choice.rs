//! Which agent, model and effort the user may choose, and what is chosen.

use std::collections::HashMap;

use agentmux::{AgentError, AgentKind, Agents, Model};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::config::{Config, ConfigError, Store};

/// What the header of the window shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Options {
    /// Every agent we know.
    pub agents: Vec<AgentOption>,
    /// The chosen one.
    pub agent: AgentKind,
    /// Its models.
    pub models: Vec<Model>,
    /// The id of the chosen one.
    pub model: String,
    /// The chosen effort. Without it the agent decides.
    pub effort: Option<String>,
    /// Why the models are unknown, for the user. Then there is only the model of the settings.
    pub problem: Option<String>,
}

/// An agent in the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AgentOption {
    /// The agent.
    pub id: AgentKind,
    /// Its name for people.
    pub name: &'static str,
    /// Whether its program is on this computer.
    pub is_installed: bool,
}

/// What the user changed in the header. From the window it comes as `{"model": "haiku"}`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Change {
    /// Another agent. Its first model comes with it.
    Agent(AgentKind),
    /// Another model of the same agent.
    Model(String),
    /// Another effort, or none.
    Effort(Option<String>),
}

/// A choice was not made, and the one before it stands.
#[derive(Debug, thiserror::Error)]
pub enum ChoiceError {
    /// The agent is missing or signed out.
    #[error(transparent)]
    Agent(#[from] AgentError),
    /// The settings were not saved.
    #[error(transparent)]
    Config(#[from] ConfigError),
}

/// The models of each agent, asked for once. Cursor needs seconds to list them.
#[derive(Debug, Default)]
pub(crate) struct Catalogue {
    known: Mutex<HashMap<AgentKind, Vec<Model>>>,
}

impl Catalogue {
    /// What the user can choose now. Asks the agent, and blocks, the first time.
    pub(crate) fn options(&self, agents: &Agents, store: &Store) -> Options {
        let mut config = store.current();
        let (models, problem) = match self.models(agents, config.agent) {
            Ok(models) => {
                fit(&mut config, &models);
                (models, None)
            }
            Err(error) => (vec![only_known_by_id(&config)], Some(error.to_string())),
        };
        let agents = AgentKind::ALL.map(|agent| AgentOption {
            id: agent,
            name: agent.display_name(),
            is_installed: agents.is_installed(agent),
        });
        Options {
            agents: agents.into(),
            agent: config.agent,
            models,
            model: config.model,
            effort: config.effort,
            problem,
        }
    }

    /// Makes the change, if it is possible.
    pub(crate) fn change(
        &self,
        agents: &Agents,
        store: &Store,
        change: Change,
    ) -> Result<(), ChoiceError> {
        let agent = match change {
            Change::Agent(agent) => {
                // The user may have signed in since we asked.
                self.known.lock().remove(&agent);
                agent
            }
            Change::Model(_) | Change::Effort(_) => store.current().agent,
        };
        let models = self.models(agents, agent)?;
        store.change(|config| {
            match change {
                Change::Agent(agent) => config.agent = agent,
                Change::Model(model) => config.model = model,
                Change::Effort(effort) => config.effort = effort,
            }
            fit(config, &models);
        })?;
        Ok(())
    }

    fn models(&self, agents: &Agents, agent: AgentKind) -> Result<Vec<Model>, AgentError> {
        if let Some(models) = self.known.lock().get(&agent) {
            return Ok(models.clone());
        }
        // Not under the lock: this can take seconds.
        let models = agents.models(agent)?;
        self.known.lock().insert(agent, models.clone());
        Ok(models)
    }
}

/// Corrects a choice the agent does not have, such as a model of last year or of another agent.
fn fit(config: &mut Config, models: &[Model]) {
    let chosen = models.iter().find(|model| model.id == config.model);
    let Some(model) = chosen.or_else(|| models.first()) else {
        return;
    };
    config.model.clone_from(&model.id);
    let is_possible = config
        .effort
        .as_ref()
        .is_some_and(|effort| model.efforts.contains(effort));
    if !is_possible {
        config.effort.clone_from(&model.default_effort);
    }
}

fn only_known_by_id(config: &Config) -> Model {
    Model {
        id: config.model.clone(),
        label: config.model.clone(),
        efforts: config.effort.iter().cloned().collect(),
        default_effort: config.effort.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_names_one_change() {
        let change = |json| serde_json::from_str::<Change>(json).unwrap();

        assert_eq!(
            change(r#"{"agent":"grok"}"#),
            Change::Agent(AgentKind::Grok)
        );
        assert_eq!(
            change(r#"{"model":"haiku"}"#),
            Change::Model("haiku".to_owned())
        );
        assert_eq!(change(r#"{"effort":null}"#), Change::Effort(None));
    }
}
