//! Asks the real agent of the bundled settings, the way the window does: `just live "Fix grammar." "Their is two bugs."`
//!
//! The tests use agents that are scripts. This shows the whole way with a real one, and prints when each
//! piece of the answer came. It spends a little of your plan.

use std::io::{self, Write as _};
use std::sync::mpsc;
use std::time::Instant;

use agentmux::{Agents, Event};
use cicero::{App, Store};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let instruction = arguments
        .next()
        .ok_or("the first argument is the instruction")?;
    let source = arguments.next().unwrap_or_default();
    // A folder of its own, so that the settings are the bundled ones and the user's stay alone.
    let folder = tempfile::tempdir()?;
    let app = App::new(
        Agents::discover(),
        Store::open_at(folder.path().join("config.yml"))?,
    );

    let started = Instant::now();
    let (sender, events) = mpsc::channel();
    app.ask(instruction, source, move |event| {
        let _gone = sender.send(event);
    })?;
    let mut out = io::stdout();
    for event in events {
        writeln!(out, "{:>6} ms  {event:?}", started.elapsed().as_millis())?;
        if matches!(event, Event::Error { .. }) {
            return Err("no answer".into());
        }
    }
    Ok(())
}
