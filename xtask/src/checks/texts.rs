//! Files are short, say what they are for, and point to things that exist.

use std::collections::BTreeSet;

use crate::repository::{Repository, SourceFile};

/// Lines of production code after which a file holds more than one responsibility.
const MAX_LINES: usize = 350;

/// Every file of code opens with what it is for.
pub(crate) fn headers(repository: &Repository) -> Vec<String> {
    let silent = repository
        .rust_files()
        .filter(|file| !file.text.starts_with("//! "))
        .chain(
            repository
                .with_extension(".js")
                .filter(|file| !file.text.starts_with("// ")),
        );
    silent
        .map(|file| {
            format!(
                "{}: starts without a comment that says what it is for (`//!` in Rust, `//` in JavaScript)",
                file.path
            )
        })
        .collect()
}

/// No file grows past [`MAX_LINES`].
pub(crate) fn file_length(repository: &Repository) -> Vec<String> {
    let long = repository
        .rust_files()
        .chain(repository.with_extension(".js"))
        .map(|file| (file, file.production_lines().count()));
    long.filter(|(_, lines)| *lines > MAX_LINES)
        .map(|(file, lines)| {
            format!("{}: {lines} lines before the tests, at most {MAX_LINES}; split it by responsibility", file.path)
        })
        .collect()
}

/// No ticket key: in a year nobody can open the ticket, and the reason must stand here.
pub(crate) fn ticket_keys(repository: &Repository) -> Vec<String> {
    let mut findings = Vec::new();
    for file in repository
        .rust_files()
        .chain(repository.with_extension(".js"))
    {
        for (number, line) in (1..).zip(file.text.lines()) {
            if line
                .split(|next: char| !next.is_alphanumeric() && next != '-')
                .any(is_ticket_key)
            {
                findings.push(format!(
                    "{}:{number}: names a ticket; write the reason itself",
                    file.path
                ));
            }
        }
    }
    findings
}

/// Capital letters, a dash and a number, but not the names of standards and algorithms.
fn is_ticket_key(word: &str) -> bool {
    const NOT_TICKETS: [&str; 6] = ["SHA", "SSH", "UTF", "RFC", "ISO", "RUSTSEC"];
    word.split_once('-').is_some_and(|(project, number)| {
        project.len() >= 2
            && project.bytes().all(|byte| byte.is_ascii_uppercase())
            && !number.is_empty()
            && number.bytes().all(|byte| byte.is_ascii_digit())
            && !NOT_TICKETS.contains(&project)
    })
}

/// Every test that `docs/architecture.md` names as the keeper of a promise exists.
pub(crate) fn promises(repository: &Repository) -> Vec<String> {
    const PROMISES: &str = "docs/architecture.md";
    let code: Vec<&str> = repository
        .rust_files()
        .map(|file| file.text.as_str())
        .collect();
    let lines = repository
        .files
        .iter()
        .filter(|file| file.path == PROMISES)
        .flat_map(|file| file.text.lines());
    let tests = lines.filter_map(|line| line.strip_suffix("` |")?.rsplit('`').next());
    tests
        .filter(|test| {
            !code
                .iter()
                .any(|code| code.contains(&format!("fn {test}(")))
        })
        .map(|test| format!("{PROMISES}: there is no test `{test}`"))
        .collect()
}

/// The bundle has the version of the crate. Tauri reads its own file, and the two drift apart.
pub(crate) fn versions(repository: &Repository) -> Vec<String> {
    const BUNDLE: &str = "tauri.conf.json";
    let version = |path: &str, key: &str| {
        let file = repository.files.iter().find(|file| file.path == path)?;
        let value = file
            .text
            .lines()
            .find_map(|line| line.trim().strip_prefix(key))?;
        value.split('"').nth(1)
    };
    let ours = version("Cargo.toml", "version = ");
    let bundle = version(BUNDLE, "\"version\": ");
    if ours == bundle {
        return Vec::new();
    }
    vec![format!(
        "{BUNDLE}: its version is not the one in Cargo.toml"
    )]
}

/// A link from one document to another file leads somewhere, and so does a `docs/…` path in code.
pub(crate) fn links(repository: &Repository) -> Vec<String> {
    let known: BTreeSet<&str> = repository
        .files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    let is_known = |path: &str| {
        known.contains(path)
            || known
                .iter()
                .any(|known| known.starts_with(&format!("{path}/")))
    };
    let mut findings = Vec::new();
    for file in repository.with_extension(".md") {
        let targets = file
            .text
            .split("](")
            .skip(1)
            .filter_map(|rest| rest.split(')').next());
        let local = targets.filter(|target| !target.contains("://") && !target.starts_with('#'));
        for target in local.filter(|target| !is_known(&resolve(file, target))) {
            findings.push(format!(
                "{}: the link to `{target}` leads nowhere",
                file.path
            ));
        }
    }
    for file in repository
        .rust_files()
        .filter(|file| !file.path.starts_with("xtask/"))
    {
        for rest in file.text.split("docs/").skip(1) {
            let name = rest
                .split(|next: char| next.is_whitespace() || "`),;".contains(next))
                .next()
                .unwrap_or_default();
            let path = format!("docs/{}", name.trim_end_matches('.'));
            if !is_known(&path) {
                findings.push(format!(
                    "{}: names `{path}`, which does not exist",
                    file.path
                ));
            }
        }
    }
    findings
}

/// The path a link in `file` means, from the root.
fn resolve(file: &SourceFile, target: &str) -> String {
    let target = target.split('#').next().unwrap_or_default();
    let mut parts: Vec<&str> = file.path.split('/').collect();
    parts.pop();
    for part in target.trim_end_matches('/').split('/') {
        match part {
            "." => {}
            ".." => drop(parts.pop()),
            part => parts.push(part),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::file;

    #[test]
    fn a_file_without_a_header_is_found() {
        assert_eq!(
            headers(&file("a.rs", "//! Does a thing.\n")),
            Vec::<String>::new()
        );
        assert_eq!(headers(&file("a.rs", "use b;\n")).len(), 1);
    }

    #[test]
    fn a_long_file_is_found_and_its_tests_do_not_count() {
        let code = "x\n".repeat(350);
        assert_eq!(
            file_length(&file("a.rs", &format!("{code}#[cfg(test)]\nx\n"))),
            Vec::<String>::new()
        );
        assert_eq!(
            file_length(&file("a.rs", &format!("{code}x\n"))),
            ["a.rs: 351 lines before the tests, at most 350; split it by responsibility"]
        );
    }

    #[test]
    fn a_ticket_key_is_found_and_a_standard_is_not() {
        assert_eq!(
            ticket_keys(&file("a.rs", "// SHA-256 and UTF-8\n")),
            Vec::<String>::new()
        );
        assert_eq!(
            ticket_keys(&file("a.rs", &format!("\n// see {}-12.\n", "ABC"))),
            ["a.rs:2: names a ticket; write the reason itself"]
        );
    }

    #[test]
    fn a_promise_without_its_test_is_found() {
        let mut repository = file(
            "docs/architecture.md",
            "| It works | `it_works` |\n| Fast | `it_is_fast` |\n",
        );
        repository
            .files
            .extend(file("a.rs", "fn it_works() {}").files);

        assert_eq!(
            promises(&repository),
            ["docs/architecture.md: there is no test `it_is_fast`"]
        );
    }

    #[test]
    fn a_bundle_with_another_version_is_found() {
        let with_bundle = |version: &str| {
            let mut repository = file("Cargo.toml", "[workspace.package]\nversion = \"1.2.3\"\n");
            let bundle = format!("{{\n  \"version\": \"{version}\",\n}}");
            repository
                .files
                .extend(file("tauri.conf.json", &bundle).files);
            repository
        };

        assert_eq!(versions(&with_bundle("1.2.3")), Vec::<String>::new());
        assert_eq!(
            versions(&with_bundle("1.2.4")),
            ["tauri.conf.json: its version is not the one in Cargo.toml"]
        );
    }

    #[test]
    fn a_broken_link_is_found() {
        let with_readme = |path: &str, text: &str| {
            let mut repository = file(path, text);
            repository.files.extend(file("docs/b.md", "").files);
            repository
        };

        assert_eq!(
            links(&with_readme(
                "docs/a.md",
                "[b](b.md#x) [c](https://c) [d](#d) [e](../docs/b.md)"
            )),
            Vec::<String>::new()
        );
        assert_eq!(
            links(&with_readme("docs/a.md", "[c](c.md)")),
            ["docs/a.md: the link to `c.md` leads nowhere"]
        );
        assert_eq!(
            links(&with_readme("a.rs", "//! See docs/b.md.\n")),
            Vec::<String>::new()
        );
        assert_eq!(
            links(&with_readme("a.rs", "//! See `docs/c.md`.\n")),
            ["a.rs: names `docs/c.md`, which does not exist"]
        );
    }
}
