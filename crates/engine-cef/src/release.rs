//! Waits until Chromium has closed the files of a profile, which it does some time after the last
//! window.

use std::{
    path::Path,
    sync::{Arc, Weak},
    thread,
    time::{Duration, Instant},
};

use meow_core::{ProfileEvent, ProfileId};
use tracing::warn;

use crate::{
    profile::folder_name,
    redirect,
    state::{Job, State, post},
};

const PAUSE: Duration = Duration::from_millis(250);
/// Chromium stores some things with files that are open for a moment only.
const QUIET: Duration = Duration::from_secs(2);
const LONGEST_REPORT: Duration = Duration::from_mins(1);

/// A closed profile whose files may still be open.
pub(crate) struct Release {
    purpose: Purpose,
    /// Its thread stops once this is gone.
    watch: Arc<()>,
}

enum Purpose {
    /// Tell the core about it.
    Report(ProfileId),
    /// Nobody needs the key of the profile with this folder name any more.
    ForgetKey(String),
}

/// What a thread found out for the [`Release`] with the same watch.
#[derive(Clone)]
pub(crate) struct Released {
    watch: Weak<()>,
    is_in_use: bool,
}

impl State {
    /// Reports once nobody uses the files of a closed profile any more. Chromium still tries to create
    /// some for seconds. With the key, that leads to the encrypted folder and fails while it is moved
    /// away. Without the key, it would take the place of the readable profile.
    pub(crate) fn await_release(&self, profile: ProfileId, folder: &Path) {
        if let Some(name) = folder_name(folder) {
            self.keep_key(name);
        }
        self.watch(folder, Purpose::Report(profile), Some(LONGEST_REPORT));
    }

    /// The profile is in its place again. If it opens now, that decides about the key.
    pub(crate) fn end_conversion(&self, folder: &Path) {
        if let Some(name) = folder_name(folder) {
            self.forget_key(name.to_owned(), folder);
        }
    }

    /// `name` is the one of the folder that Chromium knows.
    pub(crate) fn forget_key(&self, name: String, folder: &Path) {
        self.watch(folder, Purpose::ForgetKey(name), None);
    }

    /// The profile opens again.
    pub(crate) fn keep_key(&self, name: &str) {
        let is_other = |release: &Release| match &release.purpose {
            Purpose::ForgetKey(known) => known != name,
            Purpose::Report(_) => true,
        };
        self.releases.borrow_mut().retain(is_other);
    }

    /// Asking the system who uses a file can take a second.
    fn watch(&self, folder: &Path, purpose: Purpose, longest: Option<Duration>) {
        let watch = Arc::new(());
        let (folder, watched) = (folder.to_owned(), Arc::downgrade(&watch));
        self.releases.borrow_mut().push(Release { purpose, watch });
        thread::spawn(move || {
            if let Some(is_in_use) = wait(&folder, &watched, longest) {
                let watch = watched;
                post(Job::EndRelease(Released { watch, is_in_use }));
            }
        });
    }

    pub(crate) fn end_release(&self, ended: &Released) {
        let mut releases = self.releases.borrow_mut();
        let is_same = |known: &Release| ended.watch.as_ptr() == Arc::as_ptr(&known.watch);
        let Some(position) = releases.iter().position(is_same) else {
            return;
        };
        let release = releases.swap_remove(position);
        drop(releases);
        match release.purpose {
            Purpose::Report(profile) => {
                let is_in_use = ended.is_in_use;
                if is_in_use {
                    warn!("Chromium does not close the files of a profile");
                }
                self.emit_for_profile(profile, ProfileEvent::Released { is_in_use });
            }
            Purpose::ForgetKey(name) => redirect::lock(&name),
        }
    }
}

/// Returns whether the files are still in use after the longest time, or none if nobody wants to know
/// any more.
fn wait(folder: &Path, watch: &Weak<()>, longest: Option<Duration>) -> Option<bool> {
    let start = Instant::now();
    let mut used = start;
    loop {
        thread::sleep(PAUSE);
        if watch.strong_count() == 0 {
            return None;
        }
        if redirect::is_used(folder) {
            used = Instant::now();
        }
        if used.elapsed() >= QUIET {
            return Some(false);
        }
        if longest.is_some_and(|longest| start.elapsed() > longest) {
            return Some(true);
        }
    }
}
