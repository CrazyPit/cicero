//! Calls go one way: from module to module and to outside crates as `architecture.toml` says.

use crate::repository::{Repository, SourceFile};

/// A module uses only the modules below it.
pub(crate) fn modules(repository: &Repository) -> Vec<String> {
    let order = &repository.architecture.modules;
    let mut findings = Vec::new();
    for (module, file) in sources(repository) {
        let Some(position) = order.iter().position(|known| known == module) else {
            findings.push(format!(
                "architecture.toml: module `{module}` is missing from `modules`"
            ));
            continue;
        };
        let above = order.split_at(position).0;
        for (number, line) in file.production_lines() {
            for used in
                names_after(line, "crate::").filter(|used| above.iter().any(|above| above == used))
            {
                findings.push(format!(
                    "{}:{number}: `{module}` may not use `{used}`: calls go down the list in architecture.toml",
                    file.path
                ));
            }
        }
    }
    findings.sort();
    findings.dedup();
    findings
}

/// An outside crate is used only by the modules that the map lists for it.
pub(crate) fn outside_crates(repository: &Repository) -> Vec<String> {
    let mut findings = Vec::new();
    for (module, file) in sources(repository) {
        for (name, allowed) in &repository.architecture.only {
            if allowed.iter().any(|allowed| allowed == module) {
                continue;
            }
            let uses = file
                .production_lines()
                .filter(|(_, line)| !is_comment(line) && words(line).any(|word| word == name));
            for (number, _) in uses {
                findings.push(format!(
                    "{}:{number}: `{module}` may not use the crate `{name}`; architecture.toml says who may",
                    file.path
                ));
            }
        }
    }
    findings
}

/// The files of the program, each with its module. `lib.rs` and `main.rs` stand above all modules.
fn sources(repository: &Repository) -> impl Iterator<Item = (&str, &SourceFile)> {
    repository.rust_files().filter_map(|file| {
        let path = file.path.strip_prefix("src/")?;
        let module = path.split(['/', '.']).next()?;
        (!matches!(module, "lib" | "main")).then_some((module, file))
    })
}

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with("//")
}

fn words(line: &str) -> impl Iterator<Item = &str> {
    line.split(|next: char| !next.is_alphanumeric() && next != '_')
}

/// The names a line of code has right after `prefix`, also in a list such as `crate::{a, b}`.
fn names_after<'a>(line: &'a str, prefix: &'a str) -> impl Iterator<Item = &'a str> {
    let code = if is_comment(line) { "" } else { line };
    code.split(prefix).skip(1).flat_map(|rest| {
        let list = rest
            .strip_prefix('{')
            .map(|list| list.split('}').next().unwrap_or(list));
        let names = list
            .unwrap_or(rest)
            .split(if list.is_some() { ',' } else { ';' });
        names.filter_map(|name| words(name.trim()).next())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repository::Architecture;

    fn repository(files: &[(&str, &str)]) -> Repository {
        let file = |(path, text): &(&str, &str)| SourceFile {
            path: (*path).to_owned(),
            text: (*text).to_owned(),
        };
        Repository {
            architecture: Architecture {
                modules: vec!["top".to_owned(), "low".to_owned()],
                only: [("window".to_owned(), vec!["top".to_owned()])].into(),
            },
            files: files.iter().map(file).collect(),
        }
    }

    #[test]
    fn a_module_that_calls_up_is_found() {
        let repository = repository(&[
            ("src/top.rs", "use crate::low::A;\n"),
            (
                "src/low/part.rs",
                "// crate::top is fine here\nuse crate::{low, top};\nuse crate::top::B;\n#[cfg(test)]\nuse crate::top::C;\n",
            ),
            ("src/extra.rs", ""),
            ("src/lib.rs", "use crate::top;\n"),
            ("xtask/src/main.rs", "use crate::top;\n"),
        ]);

        assert_eq!(
            modules(&repository),
            [
                "architecture.toml: module `extra` is missing from `modules`",
                "src/low/part.rs:2: `low` may not use `top`: calls go down the list in architecture.toml",
                "src/low/part.rs:3: `low` may not use `top`: calls go down the list in architecture.toml",
            ]
        );
    }

    #[test]
    fn a_crate_in_the_wrong_module_is_found() {
        let repository = repository(&[
            ("src/top.rs", "use window::A;\n"),
            (
                "src/low.rs",
                "// the window is open\nfn windows() {}\nuse window::A;\n",
            ),
        ]);

        assert_eq!(
            outside_crates(&repository),
            ["src/low.rs:3: `low` may not use the crate `window`; architecture.toml says who may"]
        );
    }
}
