//! Cicero without its window and without macOS, with agents that are shell scripts.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use agentmux::{AgentKind, Agents, Event};
use cicero::{App, Change, QuickAction, SaveError, Store};
use tempfile::TempDir;

/// Longer than any of these tests takes on a busy machine.
const LONG: Duration = Duration::from_secs(15);

/// Claude's program. It answers with its arguments, and waits when the text to work on is `wait`.
const CLAUDE: &str = r#"
text=$(cat)
say() { printf '{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"%s"}}}\n' "$1"; }
for argument; do case "$last" in --model|--effort) used="$used$argument ";; esac; last=$argument; done
say "$used"
case "$text" in *wait*) exec sleep 600;; esac
echo '{"type":"result","subtype":"success","is_error":false,"result":""}'
"#;

const CURSOR: &str = "echo 'auto - Auto (default)'; echo 'grok-5 - Grok 5'";

struct Desk {
    folder: TempDir,
    app: App,
}

/// The program with these settings and agents.
fn desk(settings: &str, programs: &[(AgentKind, &str)]) -> Desk {
    let folder = tempfile::tempdir().unwrap();
    for (agent, script) in programs {
        install(folder.path(), *agent, script);
    }
    let path = folder.path().join("config.yml");
    fs::write(
        &path,
        format!("{settings}\nsystem_prompt: Be terse.\nactions: []\n"),
    )
    .unwrap();
    let folders = vec![folder.path().to_owned(), "/bin".into(), "/usr/bin".into()];
    let app = App::new(Agents::in_folders(folders), Store::open_at(path).unwrap());
    Desk { folder, app }
}

fn install(folder: &Path, agent: AgentKind, script: &str) {
    let program = folder.join(agent.program());
    fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
}

fn ask(app: &App, source: &str) -> Receiver<Event> {
    let (sender, events) = mpsc::channel();
    let sink = move |event| sender.send(event).unwrap();
    app.ask("Repeat".to_owned(), source.to_owned(), sink)
        .unwrap();
    events
}

fn next(events: &Receiver<Event>) -> Event {
    events.recv_timeout(LONG).unwrap()
}

fn chunk(text: &str) -> Event {
    Event::Chunk {
        text: text.to_owned(),
    }
}

fn action(id: &str) -> QuickAction {
    QuickAction {
        id: id.to_owned(),
        name: id.to_owned(),
        prompt: String::new(),
    }
}

fn chosen(app: &App) -> (AgentKind, String, Option<String>) {
    let config = app.store().current();
    (config.agent, config.model, config.effort)
}

#[test]
fn the_chosen_model_and_effort_answer() {
    let desk = desk("model: haiku\neffort: low", &[(AgentKind::Claude, CLAUDE)]);

    let events = ask(&desk.app, "x");

    assert_eq!(next(&events), chunk("haiku low "));
    assert_eq!(next(&events), Event::Done);
}

#[test]
fn a_new_question_stops_the_answer_before_it() {
    let desk = desk("model: haiku", &[(AgentKind::Claude, CLAUDE)]);
    let first = ask(&desk.app, "wait");
    assert_eq!(next(&first), chunk("haiku "));

    let second = ask(&desk.app, "x");

    assert_eq!(next(&first), Event::Cancelled);
    assert_eq!(next(&second), chunk("haiku "));
    assert_eq!(next(&second), Event::Done);
}

#[test]
fn stopping_ends_the_answer() {
    let desk = desk("model: haiku", &[(AgentKind::Claude, CLAUDE)]);
    let events = ask(&desk.app, "wait");
    assert_eq!(next(&events), chunk("haiku "));

    desk.app.stop();
    desk.app.stop();

    assert_eq!(next(&events), Event::Cancelled);
}

#[test]
fn every_agent_is_offered_and_the_missing_ones_are_marked() {
    let desk = desk("model: opus", &[(AgentKind::Claude, CLAUDE)]);

    let options = desk.app.options();

    let agents: Vec<_> = options
        .agents
        .iter()
        .map(|agent| (agent.id, agent.is_installed))
        .collect();
    let expected = [
        (AgentKind::Claude, true),
        (AgentKind::Codex, false),
        (AgentKind::Cursor, false),
        (AgentKind::Grok, false),
    ];
    assert_eq!(agents, expected);
    assert_eq!(options.problem, None);
}

#[test]
fn another_agent_comes_with_its_first_model() {
    let desk = desk(
        "model: opus\neffort: max",
        &[(AgentKind::Claude, CLAUDE), (AgentKind::Cursor, CURSOR)],
    );

    let options = desk.app.choose(Change::Agent(AgentKind::Cursor)).unwrap();

    let models: Vec<_> = options
        .models
        .iter()
        .map(|model| model.id.as_str())
        .collect();
    assert_eq!(models, ["auto", "grok-5"]);
    assert_eq!(
        chosen(&desk.app),
        (AgentKind::Cursor, "auto".to_owned(), None)
    );

    desk.app.choose(Change::Model("grok-5".to_owned())).unwrap();
    assert_eq!(
        chosen(&desk.app),
        (AgentKind::Cursor, "grok-5".to_owned(), None)
    );
}

#[test]
fn another_model_keeps_an_effort_it_has() {
    let desk = desk("model: opus\neffort: max", &[(AgentKind::Claude, CLAUDE)]);

    desk.app.choose(Change::Model("haiku".to_owned())).unwrap();
    assert_eq!(
        chosen(&desk.app),
        (
            AgentKind::Claude,
            "haiku".to_owned(),
            Some("max".to_owned())
        )
    );

    desk.app
        .choose(Change::Effort(Some("no such".to_owned())))
        .unwrap();
    assert_eq!(
        chosen(&desk.app),
        (
            AgentKind::Claude,
            "haiku".to_owned(),
            Some("medium".to_owned())
        )
    );
}

#[test]
fn a_model_that_is_gone_is_replaced_by_the_first() {
    let desk = desk("model: last-year", &[(AgentKind::Claude, CLAUDE)]);

    let options = desk.app.options();

    assert_eq!(
        (options.model.as_str(), options.effort.as_deref()),
        ("opus", Some("medium"))
    );
}

#[test]
fn an_agent_that_is_missing_is_not_chosen() {
    let desk = desk("model: haiku", &[(AgentKind::Claude, CLAUDE)]);

    let refused = desk
        .app
        .choose(Change::Agent(AgentKind::Codex))
        .unwrap_err();

    assert_eq!(
        refused.to_string(),
        "Codex is not installed: there is no program `codex`"
    );
    assert_eq!(chosen(&desk.app).0, AgentKind::Claude);
}

#[test]
fn without_a_list_of_models_the_chosen_one_still_stands() {
    let desk = desk(
        "agent: cursor\nmodel: grok-5",
        &[(AgentKind::Cursor, "exit 1")],
    );

    let options = desk.app.options();

    let models: Vec<_> = options
        .models
        .iter()
        .map(|model| model.id.as_str())
        .collect();
    assert_eq!((models, options.model.as_str()), (vec!["grok-5"], "grok-5"));
    assert!(options.problem.is_some());
}

#[test]
fn choosing_an_agent_again_asks_it_again() {
    let desk = desk("agent: cursor\nmodel: auto", &[(AgentKind::Cursor, CURSOR)]);
    assert_eq!(desk.app.options().models.len(), 2);
    install(desk.folder.path(), AgentKind::Cursor, "echo 'auto - Auto'");
    assert_eq!(desk.app.options().models.len(), 2);

    let options = desk.app.choose(Change::Agent(AgentKind::Cursor)).unwrap();

    assert_eq!(options.models.len(), 1);
}

#[test]
fn saving_the_actions_changes_nothing_else() {
    let desk = desk(
        "model: opus\nhotkey: alt+space",
        &[(AgentKind::Claude, CLAUDE)],
    );
    desk.app.choose(Change::Model("haiku".to_owned())).unwrap();

    desk.app.save_actions(vec![action("a")]).unwrap();

    let config = desk.app.store().current();
    assert_eq!(
        (config.model.as_str(), config.hotkey.as_str()),
        ("haiku", "alt+space")
    );
    assert_eq!(config.actions, [action("a")]);
}

#[test]
fn actions_that_look_the_same_are_not_saved() {
    let desk = desk("model: opus", &[]);

    let refused = desk.app.save_actions(vec![action("a"), action("a")]);

    assert!(matches!(refused, Err(SaveError::Action(_))));
    assert_eq!(desk.app.store().current().actions, []);
}
