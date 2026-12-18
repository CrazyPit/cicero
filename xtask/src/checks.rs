//! This namespace holds the checks, one rule family per file.
//!
//! - in: a [`Repository`] read before;
//! - out: one line per broken rule: where, what is wrong, what to do;
//! - not here: reading files (`repository`) and everything Clippy, rustfmt, Biome or cargo-deny can check.

mod arrows;
mod supply_chain;
mod texts;

use crate::repository::Repository;

/// Every finding of every check.
pub(crate) fn run_all(repository: &Repository) -> Vec<String> {
    let checks = [
        arrows::modules,
        arrows::outside_crates,
        texts::headers,
        texts::file_length,
        texts::ticket_keys,
        texts::links,
        texts::promises,
        texts::versions,
        supply_chain::dependency_comments,
        supply_chain::pinned_actions,
    ];
    checks.iter().flat_map(|check| check(repository)).collect()
}

#[cfg(test)]
fn file(path: &str, text: &str) -> Repository {
    let file = crate::repository::SourceFile {
        path: path.to_owned(),
        text: text.to_owned(),
    };
    Repository {
        files: vec![file],
        ..Repository::default()
    }
}
