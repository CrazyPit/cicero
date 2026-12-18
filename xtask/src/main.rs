//! Checks the rules of this repository that Clippy does not know: `cargo xtask check`.
//!
//! Why a program and not a page of rules: a rule nobody checks is broken within a month, and an
//! agent that reads only the file it changes never learns of it. Each check names the broken rule
//! and what to do, so that the output alone is enough to fix it.

mod checks;
mod repository;

use std::io::{self, Write as _};
use std::path::Path;
use std::process::ExitCode;

use repository::Repository;

fn main() -> ExitCode {
    let problems = if std::env::args().nth(1).as_deref() == Some("check") {
        check()
    } else {
        vec!["usage: cargo xtask check".to_owned()]
    };
    let printed = problems
        .iter()
        .try_for_each(|problem| writeln!(io::stderr(), "{problem}"));
    if problems.is_empty() && printed.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn check() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or_else(|| Path::new("."));
    Repository::read(root).map_or_else(
        |error| vec![error.to_string()],
        |repository| checks::run_all(&repository),
    )
}
