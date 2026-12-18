//! Reads the repository once, so that the checks work on plain values and their tests need no disk.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The repository cannot be checked.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ReadError {
    #[error("cannot read {0}: {1}")]
    Io(PathBuf, #[source] io::Error),
    #[error("{0} is not the TOML we expect: {1}")]
    Toml(PathBuf, #[source] Box<toml::de::Error>),
}

/// A text file. `path` is relative to the root.
#[derive(Clone, Debug)]
pub(crate) struct SourceFile {
    pub(crate) path: String,
    pub(crate) text: String,
}

/// `architecture.toml`.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Architecture {
    pub(crate) modules: Vec<String>,
    pub(crate) only: BTreeMap<String, Vec<String>>,
}

/// Everything the checks look at.
#[derive(Debug, Default)]
pub(crate) struct Repository {
    pub(crate) architecture: Architecture,
    pub(crate) files: Vec<SourceFile>,
}

impl Repository {
    /// Folders with nothing of ours to check.
    const SKIPPED: [&str; 4] = ["target", ".git", "node_modules", "gen"];
    const EXTENSIONS: [&str; 7] = ["rs", "toml", "md", "yml", "html", "js", "json"];

    pub(crate) fn read(root: &Path) -> Result<Self, ReadError> {
        let mut files = Vec::new();
        collect(root, root, &mut files)?;
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Self {
            architecture: parse(root, "architecture.toml")?,
            files,
        })
    }

    pub(crate) fn rust_files(&self) -> impl Iterator<Item = &SourceFile> {
        self.with_extension(".rs")
    }

    pub(crate) fn with_extension<'a>(
        &'a self,
        extension: &'a str,
    ) -> impl Iterator<Item = &'a SourceFile> {
        self.files
            .iter()
            .filter(move |file| file.path.ends_with(extension))
    }
}

impl SourceFile {
    /// The lines before the unit tests, numbered from 1.
    pub(crate) fn production_lines(&self) -> impl Iterator<Item = (usize, &str)> {
        (1..)
            .zip(self.text.lines())
            .take_while(|(_, line)| *line != "#[cfg(test)]")
    }
}

fn parse<T: for<'de> Deserialize<'de>>(root: &Path, path: &str) -> Result<T, ReadError> {
    let path = root.join(path);
    let text = fs::read_to_string(&path).map_err(|error| ReadError::Io(path.clone(), error))?;
    toml::from_str(&text).map_err(|error| ReadError::Toml(path, Box::new(error)))
}

fn collect(root: &Path, folder: &Path, files: &mut Vec<SourceFile>) -> Result<(), ReadError> {
    let failed = |error| ReadError::Io(folder.to_owned(), error);
    for entry in fs::read_dir(folder).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let path = entry.path();
        let kind = entry.file_type().map_err(failed)?;
        let name = entry.file_name();
        if kind.is_dir() && !Repository::SKIPPED.iter().any(|skipped| name == *skipped) {
            collect(root, &path, files)?;
        }
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or_default();
        if !kind.is_dir() && Repository::EXTENSIONS.contains(&extension) {
            let text =
                fs::read_to_string(&path).map_err(|error| ReadError::Io(path.clone(), error))?;
            let path = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .into_owned();
            files.push(SourceFile { path, text });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_texts_and_skips_build_output() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write("architecture.toml", "modules = [\"a\"]\n[only]\n");
        write("src/a.rs", "//! A.\n");
        write("src/picture.png", "");
        write("target/debug/x.rs", "");

        let repository = Repository::read(root.path()).unwrap();

        assert_eq!(repository.architecture.modules, ["a"]);
        let files: Vec<_> = repository
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect();
        assert_eq!(files, ["architecture.toml", "src/a.rs"]);
    }
}
