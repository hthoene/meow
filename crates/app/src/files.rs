//! Opens downloaded files.

use std::{
    path::{Path, PathBuf},
    thread,
};

use meow_core::FileOpener;
use tracing::warn;

/// Uses the programs of the system.
#[derive(Debug)]
pub(crate) struct Files;

impl FileOpener for Files {
    fn open(&self, file: PathBuf, missing: Box<dyn FnOnce() + Send>) {
        start(file, missing, meow_platform::open_file);
    }

    fn reveal(&self, file: PathBuf, missing: Box<dyn FnOnce() + Send>) {
        start(file, missing, meow_platform::reveal_file);
    }

    fn choose_folder(&self, current: PathBuf, chosen: Box<dyn FnOnce(Option<PathBuf>) + Send>) {
        run("choose folder", move || {
            chosen(meow_platform::choose_folder(&current));
        });
    }

    fn choose_file(
        &self,
        kind: &'static str,
        extension: &'static str,
        chosen: Box<dyn FnOnce(Option<PathBuf>) + Send>,
    ) {
        run("choose file", move || {
            chosen(meow_platform::choose_file(kind, extension));
        });
    }
}

/// The system may take a while, and a file on another computer as well.
fn start(file: PathBuf, missing: Box<dyn FnOnce() + Send>, action: fn(&Path) -> bool) {
    run("open file", move || {
        if !file.exists() {
            missing();
        } else if !action(&file) {
            warn!("the system did not open a file");
        }
    });
}

/// Runs something that waits for the system.
pub(crate) fn run(name: &str, action: impl FnOnce() + Send + 'static) {
    let started = thread::Builder::new().name(name.to_owned()).spawn(action);
    if let Err(cause) = started {
        warn!(kind = ?cause.kind(), name, "cannot start a thread");
    }
}
