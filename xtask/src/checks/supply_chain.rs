//! Whatever comes from outside is explained and pinned.

use crate::repository::Repository;

/// Every dependency in the root manifest says what it gives us, so that one nobody needs stands out.
pub(crate) fn dependency_comments(repository: &Repository) -> Vec<String> {
    let Some(manifest) = repository
        .files
        .iter()
        .find(|file| file.path == "Cargo.toml")
    else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let section = manifest
        .text
        .split("[workspace.dependencies]")
        .nth(1)
        .unwrap_or_default();
    let mut previous = "";
    for line in section.lines().take_while(|line| !line.starts_with('[')) {
        let is_dependency = line.contains(" = ") && !line.starts_with([' ', '#']);
        if is_dependency && !previous.starts_with('#') && !line.contains("path = ") {
            let name = line.split(" = ").next().unwrap_or_default();
            findings.push(format!(
                "Cargo.toml: `{name}` needs a comment above it: what it gives us and why"
            ));
        }
        previous = line;
    }
    findings
}

/// A GitHub action is pinned to a commit. A tag can be moved to other code, and that code would run
/// with our secrets.
pub(crate) fn pinned_actions(repository: &Repository) -> Vec<String> {
    let mut findings = Vec::new();
    for file in repository
        .with_extension(".yml")
        .filter(|file| file.path.starts_with(".github/workflows/"))
    {
        for (number, line) in (1..).zip(file.text.lines()) {
            let Some((_, action)) = line.split_once("uses: ") else {
                continue;
            };
            let commit = action.split(['@', ' ']).nth(1).unwrap_or_default();
            let is_pinned =
                commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit());
            if !is_pinned && !action.starts_with("./") {
                findings.push(format!(
                    "{}:{number}: pin the action to a commit, with its version in a comment",
                    file.path
                ));
            }
        }
        if !file.text.contains("\npermissions:") {
            findings.push(format!(
                "{}: say which `permissions` the workflow needs at the top",
                file.path
            ));
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::file;

    #[test]
    fn an_unexplained_dependency_is_found() {
        let manifest = "[workspace.dependencies]\nours = { path = \"x\" }\n# Why.\na = \"1\"\nb = \"1\"\n\n[other]\nc = \"1\"\n";

        assert_eq!(
            dependency_comments(&file("Cargo.toml", manifest)),
            ["Cargo.toml: `b` needs a comment above it: what it gives us and why"]
        );
    }

    #[test]
    fn an_action_pinned_to_a_tag_is_found() {
        let workflow = |action: &str| {
            file(
                ".github/workflows/a.yml",
                &format!("on: push\npermissions: {{}}\n  - uses: {action}\n"),
            )
        };
        let commit = "0123456789012345678901234567890123456789";

        assert_eq!(
            pinned_actions(&workflow(&format!("a/b@{commit} # v1"))),
            Vec::<String>::new()
        );
        assert_eq!(
            pinned_actions(&workflow("a/b@v1")),
            [
                ".github/workflows/a.yml:3: pin the action to a commit, with its version in a comment"
            ]
        );
        assert_eq!(
            pinned_actions(&file(".github/workflows/a.yml", "on: push\n")),
            [".github/workflows/a.yml: say which `permissions` the workflow needs at the top"]
        );
    }
}
