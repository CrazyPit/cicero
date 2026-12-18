//! The log: on the standard error, and in `~/.cicero/logs/cicero.log`, because an application started
//! from the Dock has no standard error anybody could read.
//!
//! The user's text, the instructions and the answers never go into it.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::Path;
use std::sync::Arc;

use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::layer;
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;

use crate::config;

/// A file this large is put aside at the start, in the place of the one put aside before.
const LARGE: u64 = 1024 * 1024;

pub(crate) fn start() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_unset| EnvFilter::new("cicero=info,agentmux=info,warn"));
    // Without a file there is still the standard error.
    let file = config::folder()
        .ok()
        .and_then(|folder| open(&folder.join("logs")).ok());
    let file = file.map(|file| layer().with_ansi(false).with_writer(Arc::new(file)));
    let started = tracing_subscriber::registry()
        .with(filter)
        .with(layer().with_writer(io::stderr))
        .with(file)
        .try_init();
    // It fails when there is a log already, and that one is as good.
    drop(started);
}

fn open(folder: &Path) -> io::Result<File> {
    fs::create_dir_all(folder)?;
    let path = folder.join("cicero.log");
    if fs::metadata(&path).is_ok_and(|file| file.len() >= LARGE) {
        fs::rename(&path, folder.join("cicero.old.log"))?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_log_is_put_aside() {
        let folder = tempfile::tempdir().unwrap();
        let size = |name: &str| {
            fs::metadata(folder.path().join(name))
                .map(|file| file.len())
                .ok()
        };
        open(folder.path()).unwrap().set_len(LARGE - 1).unwrap();
        open(folder.path()).unwrap();
        assert_eq!(
            (size("cicero.log"), size("cicero.old.log")),
            (Some(LARGE - 1), None)
        );

        open(folder.path()).unwrap().set_len(LARGE).unwrap();
        open(folder.path()).unwrap();

        assert_eq!(
            (size("cicero.log"), size("cicero.old.log")),
            (Some(0), Some(LARGE))
        );
    }
}
