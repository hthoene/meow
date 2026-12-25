//! Makes sure that only one process uses the data of the user at a time.
//!
//! Whoever starts Meow again starts another process. That one hands its arguments over to the first
//! and ends, but only once Chromium runs. Until then it must not touch anything.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use meow_core::{ApplicationSettings, Environment, Launch, Preparation, Store};
use tracing::warn;

const LOCK: &str = "in-use";

/// Stays open until the process ends, which releases it.
static HELD: OnceLock<File> = OnceLock::new();

/// What starts the browser, as far as this process may already prepare it.
pub(crate) enum Instance {
    First(Box<Preparation>),
    /// Another process uses the data. It could end before this one asks it, so this can still become
    /// the only one.
    Another(File, Box<Environment>, Launch),
}

impl Instance {
    pub(crate) fn new(data: &Path, environment: Environment, launch: Launch) -> Self {
        match open_lock(data) {
            Ok(lock) => match lock.try_lock() {
                Ok(()) => hold(lock),
                Err(TryLockError::WouldBlock) => {
                    return Self::Another(lock, Box::new(environment), launch);
                }
                Err(TryLockError::Error(cause)) => report(&cause),
            },
            Err(cause) => report(&cause),
        }
        let preparation = Preparation::new(environment, launch);
        Self::First(Box::new(preparation))
    }

    /// What Chromium needs to know while it starts.
    pub(crate) fn settings(&self) -> ApplicationSettings {
        match self {
            Self::First(preparation) => preparation.settings().clone(),
            Self::Another(_, environment, _) => Store::read(&environment.folders.application()),
        }
    }

    /// The folder of the profile that certainly opens first.
    pub(crate) fn first_profile(&self) -> Option<PathBuf> {
        match self {
            Self::First(preparation) => preparation.first_profile(),
            Self::Another(..) => None,
        }
    }

    /// Called once it is certain that no other process runs any more.
    pub(crate) fn prepare(self) -> Preparation {
        match self {
            Self::First(preparation) => *preparation,
            Self::Another(lock, environment, launch) => {
                // The other process is about to end.
                match lock.lock() {
                    Ok(()) => hold(lock),
                    Err(cause) => report(&cause),
                }
                Preparation::new(*environment, launch)
            }
        }
    }
}

fn open_lock(data: &Path) -> io::Result<File> {
    fs::create_dir_all(data)?;
    let mut options = File::options();
    options.create(true).truncate(false).write(true);
    options.open(data.join(LOCK))
}

fn hold(lock: File) {
    // There is only one browser per process.
    drop(HELD.set(lock));
}

fn report(cause: &io::Error) {
    warn!(kind = ?cause.kind(), "cannot find out whether Meow already runs");
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use meow_core::{Folders, Platform};

    use super::*;

    #[test]
    fn a_second_process_does_not_prepare_the_browser() {
        let data = tempfile::tempdir().unwrap();
        let start = || {
            let environment = Environment {
                folders: Folders::new(data.path().to_owned()),
                platform: Platform::Linux,
                language: "en-US".to_owned(),
                version: "0.0.0",
                modules: &[],
                add_ons: &crate::add_ons::AddOns,
                clipboard: Arc::new(meow_platform::Clipboard::default()),
                clock: meow_core::system_time,
                secrets: &crate::secrets::SystemSecrets,
                file_opener: &crate::files::Files,
                programs: &crate::programs::SystemPrograms,
                default_browser: &crate::default_browser::SystemBrowser,
                app_entries: &crate::entries::SystemEntries,
                other_browsers: Vec::new,
            };
            Instance::new(data.path(), environment, Launch::default())
        };
        assert!(matches!(start(), Instance::First(_)));
        assert!(matches!(start(), Instance::Another(..)));
    }
}
