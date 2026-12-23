//! The add-ons on the disk.
//!
//! Each is one file with its identifier as the name. A new version replaces it in one step, so a crash or
//! a full disk leaves the old one. Next to it is a folder with its compiled code. A file is renamed before anything of a removed add-on is deleted. If that
//! is interrupted, the next start continues.

use std::{
    io,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Sender, channel},
    },
    thread::{self, JoinHandle},
};

use meow_addon_file::{AddOnFile, EXTENSION};
use meow_files::Files;
use meow_module_api::{ApiVersion, Manifest};
use tracing::{error, warn};

use super::StoredAddOn;
use crate::modules::ModuleStorage;

/// The folder with the compiled code. It can be made again from the file at any time.
const COMPILED: &str = "compiled";
const NEW: &str = "new";
const REMOVED: &str = "removed";

type Job = Box<dyn FnOnce() + Send>;

/// Changes the files one after the other on a thread of its own.
pub(crate) struct AddOnStore {
    folder: Files,
    /// The folder with the data of all modules.
    data: Files,
    /// Starts with the first change.
    thread: Option<(Sender<Job>, JoinHandle<()>)>,
}

impl AddOnStore {
    pub(crate) const fn new(folder: Files, data: Files) -> Self {
        Self {
            folder,
            data,
            thread: None,
        }
    }

    /// Where the file of an add-on is once it is installed.
    pub(crate) fn file(&self, id: &str) -> StoredAddOnFile {
        StoredAddOnFile {
            folder: self.folder.clone(),
            name: name(id, EXTENSION),
        }
    }

    /// Calls `done` on another thread. After an error, everything is as it was.
    pub(crate) fn install(
        &mut self,
        id: &str,
        content: Vec<u8>,
        done: impl FnOnce(io::Result<()>) + Send + 'static,
    ) {
        let (folder, data) = (self.folder.clone(), self.data.clone());
        let id = id.to_owned();
        self.run(Box::new(move || {
            let removed = finish_earlier_removal(&folder, &data, &id);
            done(removed.and_then(|()| replace(&folder, &id, &content)));
        }));
    }

    /// Removes an add-on with its data, to which nothing may be added through these any more.
    pub(crate) fn remove(&mut self, id: &str, storages: Vec<Arc<ModuleStorage>>) {
        let (folder, data) = (self.folder.clone(), self.data.clone());
        let id = id.to_owned();
        self.run(Box::new(move || {
            for storage in storages {
                storage.close();
            }
            let renamed = folder.rename(name(&id, EXTENSION), name(&id, REMOVED));
            if let Err(cause) = renamed.and_then(|()| finish_removal(&folder, &data, &id)) {
                error!(module = id, kind = ?cause.kind(), "cannot remove an add-on completely");
            }
        }));
    }

    fn run(&mut self, job: Job) {
        let (jobs, _) = self.thread.get_or_insert_with(|| {
            let (jobs, received) = channel::<Job>();
            let run = move || received.into_iter().for_each(|job| job());
            (jobs, thread::spawn(run))
        });
        if jobs.send(job).is_err() {
            error!("a change of the add-ons is lost");
        }
    }
}

/// Waits until the last change is on the disk.
impl Drop for AddOnStore {
    fn drop(&mut self) {
        if let Some((jobs, thread)) = self.thread.take() {
            drop(jobs);
            if thread.join().is_err() {
                error!("a change of the add-ons is not complete");
            }
        }
    }
}

/// All add-ons in a folder by their names, after finishing what a crash interrupted.
pub(crate) fn load(folder: &Files, data: &Files) -> Vec<StoredAddOn> {
    let entries = match folder.entries("") {
        Ok(entries) => entries,
        Err(cause) => {
            if cause.kind() != io::ErrorKind::NotFound {
                error!(kind = ?cause.kind(), "cannot read the add-ons");
            }
            return Vec::new();
        }
    };
    let mut found = Vec::new();
    for entry in entries {
        let Some((id, kind)) = entry.name.rsplit_once('.') else {
            continue;
        };
        let cleaned = match kind {
            EXTENSION => {
                let file = StoredAddOnFile {
                    folder: folder.clone(),
                    name: entry.name.clone(),
                };
                found.push(describe(id, file));
                Ok(())
            }
            REMOVED => finish_removal(folder, data, id),
            NEW => folder.remove_file(&entry.name),
            COMPILED if !may_keep_compiled(folder, id) => remove_folder(folder, &entry.name),
            _ => Ok(()),
        };
        if let Err(cause) = cleaned {
            warn!(kind = ?cause.kind(), "something of an add-on stays until the next start");
        }
    }
    found.sort_by(|one, other| one.file.name.cmp(&other.file.name));
    found
}

/// The file of an add-on in its profile.
#[derive(Clone)]
pub(crate) struct StoredAddOnFile {
    folder: Files,
    name: String,
}

impl StoredAddOnFile {
    pub(super) fn read(&self) -> io::Result<Vec<u8>> {
        self.folder.read(&self.name)
    }

    /// Where its compiled code may stay.
    pub(super) fn compiled(&self) -> Option<PathBuf> {
        let (id, _) = self.name.rsplit_once('.')?;
        let is_allowed = may_keep_compiled(&self.folder, id);
        is_allowed.then(|| self.folder.path(name(id, COMPILED)).ok())?
    }

    pub(super) fn open(&self) -> io::Result<AddOnFile> {
        AddOnFile::parse(self.read()?, ApiVersion::CURRENT).map_err(io::Error::other)
    }
}

fn describe(id: &str, file: StoredAddOnFile) -> StoredAddOn {
    let manifest = file.open().and_then(|add_on| {
        let manifest = add_on.manifest().clone();
        let is_same = manifest.id == id;
        is_same
            .then_some(manifest)
            .ok_or_else(|| io::ErrorKind::InvalidData.into())
    });
    if let Err(cause) = &manifest {
        error!(module = id, %cause, "an installed add-on is damaged");
    }
    StoredAddOn {
        is_damaged: manifest.is_err(),
        manifest: manifest.unwrap_or_else(|_| Manifest::new(id, id, "", ApiVersion::CURRENT)),
        file,
    }
}

fn replace(folder: &Files, id: &str, content: &[u8]) -> io::Result<()> {
    folder.create_folder("")?;
    let new = name(id, NEW);
    let replaced = folder.write_through(&new, content);
    let replaced = replaced.and_then(|()| folder.rename(&new, name(id, EXTENSION)));
    if let Err(cause) = &replaced {
        error!(module = id, kind = ?cause.kind(), "cannot store an add-on");
        // It may not even exist, and disappears with the next start otherwise.
        let _ = folder.remove_file(&new);
    }
    replaced
}

/// Otherwise the next start would delete the data of the add-on that comes now.
fn finish_earlier_removal(folder: &Files, data: &Files, id: &str) -> io::Result<()> {
    match folder.metadata(name(id, REMOVED)) {
        Ok(_) => finish_removal(folder, data, id),
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(cause) => Err(cause),
    }
}

fn finish_removal(folder: &Files, data: &Files, id: &str) -> io::Result<()> {
    remove_folder(data, id)?;
    remove_folder(folder, &name(id, COMPILED))?;
    folder.remove_file(name(id, REMOVED))
}

fn remove_folder(files: &Files, name: &str) -> io::Result<()> {
    match files.remove_folder(name) {
        Err(cause) if cause.kind() != io::ErrorKind::NotFound => Err(cause),
        _ => Ok(()),
    }
}

/// Compiled code is always readable, and would tell which add-ons a protected profile has.
fn may_keep_compiled(folder: &Files, id: &str) -> bool {
    folder.encryption().is_none() && folder.exists(name(id, EXTENSION))
}

/// Identifiers contain dots, so nothing in them may be mistaken for the extension.
fn name(id: &str, extension: &str) -> String {
    format!("{id}.{extension}")
}

#[cfg(test)]
mod tests;
