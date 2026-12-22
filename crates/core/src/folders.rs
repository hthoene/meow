//! Where Meow stores what.
//!
//! ```text
//! application.json              what applies to all profiles
//! profiles/                     belongs to the engine, which also keeps shared data here
//! profiles/profile-<id>/        everything about one profile, the engine's part and Meow's
//! profiles/profile-<id>/Meow/   settings, open and closed tabs, add-ons, and the data of modules
//! temporary/<id>/               data of modules in a temporary profile
//! ```
//!
//! Nothing outside the folder of a profile tells which websites it visits or treats differently. A
//! profile can therefore be deleted or encrypted as one folder.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use tracing::warn;

use crate::{
    ApplicationSettings, ProfileId, Store,
    removal::{self, Removal},
};

const OWN_FOLDER: &str = "Meow";

/// The folder for everything Meow stores about the user.
#[derive(Debug, Clone)]
pub struct Folders {
    data: PathBuf,
}

impl Folders {
    pub fn new(data: PathBuf) -> Self {
        Self { data }
    }

    /// The file for what applies to all profiles.
    pub fn application(&self) -> PathBuf {
        self.data.join("application.json")
    }

    /// The folder of the engine. Chromium insists that profiles are directly in it.
    pub fn profiles(&self) -> PathBuf {
        self.data.join("profiles")
    }

    pub fn profile(&self, id: ProfileId) -> ProfileFolder {
        let folder = self.profiles().join(format!("profile-{}", id.0));
        ProfileFolder {
            own: folder.join(OWN_FOLDER),
            engine: Some(folder),
        }
    }

    pub(crate) fn temporary_profile(&self, id: ProfileId) -> ProfileFolder {
        ProfileFolder {
            own: self.temporary().join(id.0.to_string()),
            engine: None,
        }
    }

    /// Removes what temporary profiles left behind in a crash.
    pub(crate) fn clean_up(&self) {
        remove(&self.temporary());
    }

    /// Removes what is left of deleted profiles. Called after the engine has ended, which may write
    /// into their folders until then.
    pub fn remove_deleted_profiles(&self) {
        let settings = Store::<ApplicationSettings>::read(&self.application());
        for id in settings.deleted_profiles {
            let folder = self.profile(id);
            if folder
                .engine()
                .is_some_and(|folder| !removal::remove(folder))
            {
                warn!("data of a deleted profile stays until the next start");
            }
        }
    }

    fn temporary(&self) -> PathBuf {
        self.data.join("temporary")
    }
}

/// The place for the data of one profile. That of a temporary profile disappears with this value.
#[derive(Debug)]
pub struct ProfileFolder {
    engine: Option<PathBuf>,
    own: PathBuf,
}

impl ProfileFolder {
    /// The folder for the engine, or none if it must not write anything to the disk.
    pub fn engine(&self) -> Option<&Path> {
        self.engine.as_deref()
    }

    /// The folder for what only Meow knows. It is inside of the other one.
    pub fn own(&self) -> &Path {
        &self.own
    }

    pub fn settings(&self) -> PathBuf {
        self.own.join("settings.json")
    }

    /// The file for the open tabs.
    pub(crate) fn session(&self) -> PathBuf {
        self.own.join("session.json")
    }

    /// The file for tabs that were closed a short while ago.
    pub(crate) fn closed_tabs(&self) -> PathBuf {
        self.own.join("closed-tabs.json")
    }

    pub fn modules(&self) -> PathBuf {
        self.own.join("modules")
    }

    /// The folder for add-ons that the user installed, or none if the profile cannot have any.
    pub(crate) fn add_ons(&self) -> Option<PathBuf> {
        (!self.is_temporary()).then(|| self.own.join("add-ons"))
    }

    pub(crate) fn exists(&self) -> bool {
        self.engine.as_deref().is_some_and(Path::exists)
    }

    /// Removes everything about a stored profile that is not open any more.
    pub(crate) fn remove(&self) -> Option<Removal> {
        self.engine.clone().map(Removal::start)
    }

    pub(crate) fn is_temporary(&self) -> bool {
        self.engine.is_none()
    }
}

impl Drop for ProfileFolder {
    fn drop(&mut self) {
        if self.is_temporary() {
            remove(&self.own);
            if let Some(all) = self.own.parent() {
                // Fails as long as there is another temporary profile.
                let _ = fs::remove_dir(all);
            }
        }
    }
}

fn remove(folder: &Path) {
    match fs::remove_dir_all(folder) {
        Err(cause) if cause.kind() != io::ErrorKind::NotFound => {
            warn!(kind = ?cause.kind(), "data of a temporary profile stays until the next start");
        }
        _ => {}
    }
}
