//! Where Meow stores what.
//!
//! ```text
//! application.json              what applies to all profiles
//! profiles/                     belongs to the engine, which also keeps shared data here
//! profiles/profile-<id>/        everything about one profile, the engine's part and Meow's
//! profiles/profile-<id>/Meow/   settings, bookmarks, history, open and closed tabs, add-ons, data of modules
//! protected/profile-<id>/       the same for a profile with a password, see `meow-files`
//! temporary/<id>/               data of modules in a temporary profile
//! ```
//!
//! Nothing outside the folder of a profile tells which websites it visits or treats differently. A
//! profile can therefore be deleted or encrypted as one folder.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

use meow_files::{Files, ProtectedFolder};
use tracing::warn;

use crate::{
    ApplicationSettings, EngineFolders, ProfileId, Store,
    removal::{self, Removal},
    stored_file::StoredFile,
};

const OWN_FOLDER: &str = "Meow";
const PROFILE: &str = "profile-";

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
    pub fn application(&self) -> StoredFile {
        StoredFile::new(Files::readable(self.data.clone()), "application.json")
    }

    /// The folder of the engine. Chromium insists that profiles are directly in it.
    pub fn profiles(&self) -> PathBuf {
        self.data.join("profiles")
    }

    /// The folder with the encrypted files of profiles that have a password.
    pub fn protected_profiles(&self) -> PathBuf {
        self.data.join("protected")
    }

    /// A stored profile without a password.
    pub fn profile(&self, id: ProfileId) -> ProfileFolder {
        self.unlocked_profile(id, Files::readable(self.profile_path(id)))
    }

    /// A stored profile with a password, whose files are open.
    pub(crate) fn unlocked_profile(&self, id: ProfileId, files: Files) -> ProfileFolder {
        ProfileFolder {
            own: files.folder(OWN_FOLDER),
            engine: Some((self.profile_path(id), files)),
        }
    }

    pub(crate) fn temporary_profile(&self, id: ProfileId) -> ProfileFolder {
        let folder = self.temporary().join(id.0.to_string());
        ProfileFolder {
            own: Files::readable(folder),
            engine: None,
        }
    }

    /// The place of a stored profile with its password. It has none if nothing exists there.
    pub(crate) fn protected(&self, id: ProfileId) -> ProtectedFolder {
        let protected = self.protected_profiles().join(folder_name(id));
        ProtectedFolder::new(self.profile_path(id), protected)
    }

    /// Whether there is something on the disk that belongs to this number.
    pub(crate) fn has_data(&self, id: ProfileId) -> bool {
        let paths = self.protected(id).all_paths();
        paths.iter().any(|path| path.exists())
    }

    /// Brings everything in order that a crash interrupted.
    pub(crate) fn clean_up(&self) {
        remove(&self.temporary());
        for id in self.changed_profiles() {
            if let Err(cause) = self.protected(id).recover() {
                warn!(kind = ?cause.kind(), "a profile could not be recovered completely");
            }
        }
    }

    fn changed_profiles(&self) -> BTreeSet<ProfileId> {
        let entries = fs::read_dir(self.protected_profiles());
        let entries = entries.into_iter().flatten().flatten();
        entries
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let id = name.strip_prefix(PROFILE)?.split('.').next()?;
                id.parse().ok().map(ProfileId)
            })
            .collect()
    }

    /// Removes a stored profile that is not open any more while Meow goes on. The file that keeps the
    /// engine from writing readable data into the place of a protected one stays until the end.
    pub(crate) fn remove_profile(&self, id: ProfileId) -> Removal {
        let paths = self.protected(id).all_paths().into_iter();
        Removal::start(paths.filter(|path| !path.is_file()).collect())
    }

    /// Removes what is left of deleted profiles. Called after the engine has ended, which may write
    /// into their folders until then.
    pub fn remove_deleted_profiles(&self) {
        let settings = Store::<ApplicationSettings>::read(&self.application());
        for id in settings.deleted_profiles {
            if let Err(cause) = removal::finish(&self.protected(id).all_paths()) {
                warn!(kind = ?cause.kind(), "data of a deleted profile stays until the next start");
            }
        }
    }

    fn profile_path(&self, id: ProfileId) -> PathBuf {
        self.profiles().join(folder_name(id))
    }

    fn temporary(&self) -> PathBuf {
        self.data.join("temporary")
    }
}

fn folder_name(id: ProfileId) -> String {
    format!("{PROFILE}{}", id.0)
}

/// The place for the data of one profile. That of a temporary profile disappears with this value.
#[derive(Debug)]
pub struct ProfileFolder {
    /// The path that the engine knows and the files there. None if it must not write anything.
    engine: Option<(PathBuf, Files)>,
    own: Files,
}

impl ProfileFolder {
    /// What the engine needs to know, or none if it must not write anything to the disk.
    pub fn engine(&self) -> Option<EngineFolders> {
        let (data, files) = self.engine.clone()?;
        Some(EngineFolders {
            data,
            files,
            own: self.own.clone(),
        })
    }

    /// The folder for what only Meow knows. It is inside of the other one.
    pub fn own(&self) -> &Files {
        &self.own
    }

    pub fn settings(&self) -> StoredFile {
        self.own_file("settings.json")
    }

    /// The file for the open tabs.
    pub(crate) fn session(&self) -> StoredFile {
        self.own_file("session.json")
    }

    /// The file for tabs that were closed a short while ago.
    pub(crate) fn closed_tabs(&self) -> StoredFile {
        self.own_file("closed-tabs.json")
    }

    /// The file for permissions that end with a visit.
    pub(crate) fn visits(&self) -> StoredFile {
        self.own_file("visit-permissions.json").irreplaceable()
    }

    pub(crate) fn bookmarks(&self) -> StoredFile {
        self.own_file("bookmarks.json").irreplaceable()
    }

    fn own_file(&self, name: &'static str) -> StoredFile {
        StoredFile::new(self.own.clone(), name)
    }

    /// The folder for add-ons that the user installed, or none if the profile cannot have any.
    pub(crate) fn add_ons(&self) -> Option<Files> {
        (!self.is_temporary()).then(|| self.own.folder("add-ons"))
    }

    pub(crate) fn modules(&self) -> Files {
        self.own.folder("modules")
    }

    pub(crate) fn is_temporary(&self) -> bool {
        self.engine.is_none()
    }
}

impl Drop for ProfileFolder {
    fn drop(&mut self) {
        if !self.is_temporary() {
            return;
        }
        if let Ok(folder) = self.own.path("") {
            remove(&folder);
            if let Some(all) = folder.parent() {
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
