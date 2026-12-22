//! The add-ons on the disk.
//!
//! Each is one file with its identifier as the name. A new version replaces it in one step, so a crash or
//! a full disk leaves the old one. A file is renamed before anything of a removed add-on is deleted. If that
//! is interrupted, the next start continues.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Sender, channel},
    },
    thread::{self, JoinHandle},
};

use meow_addon_file::{AddOnFile, EXTENSION};
use meow_module_api::{ApiVersion, Manifest};
use tracing::{error, warn};

use super::StoredAddOn;
use crate::modules::{ModuleStorage, write_completely};

const NEW: &str = "new";
const REMOVED: &str = "removed";

type Job = Box<dyn FnOnce() + Send>;

/// Changes the files one after the other on a thread of its own.
pub(crate) struct AddOnStore {
    folder: PathBuf,
    /// The folder with the data of all modules.
    data: PathBuf,
    /// Starts with the first change.
    thread: Option<(Sender<Job>, JoinHandle<()>)>,
}

impl AddOnStore {
    pub(crate) const fn new(folder: PathBuf, data: PathBuf) -> Self {
        Self {
            folder,
            data,
            thread: None,
        }
    }

    /// Where the file of an add-on is once it is installed.
    pub(crate) fn file(&self, id: &str) -> PathBuf {
        path(&self.folder, id, EXTENSION)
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
            let marker = path(&folder, &id, REMOVED);
            let renamed = fs::rename(path(&folder, &id, EXTENSION), &marker);
            if let Err(cause) = renamed.and_then(|()| finish_removal(&marker, &data, &id)) {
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
pub(crate) fn load(folder: &Path, data: &Path) -> Vec<StoredAddOn> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(cause) => {
            if cause.kind() != io::ErrorKind::NotFound {
                error!(kind = ?cause.kind(), "cannot read the add-ons");
            }
            return Vec::new();
        }
    };
    let mut found = Vec::new();
    for file in entries.flatten().map(|entry| entry.path()) {
        let name = file.file_name().and_then(|name| name.to_str());
        let Some((id, kind)) = name.and_then(|name| name.rsplit_once('.')) else {
            continue;
        };
        let cleaned = match kind {
            EXTENSION => {
                found.push(describe(id, &file));
                Ok(())
            }
            REMOVED => finish_removal(&file, data, id),
            NEW => fs::remove_file(&file),
            _ => Ok(()),
        };
        if let Err(cause) = cleaned {
            warn!(kind = ?cause.kind(), "something of an add-on stays until the next start");
        }
    }
    found.sort_by(|one, other| one.file.cmp(&other.file));
    found
}

pub(super) fn open(file: &Path) -> io::Result<AddOnFile> {
    let bytes = fs::read(file)?;
    AddOnFile::parse(bytes, ApiVersion::CURRENT).map_err(io::Error::other)
}

fn describe(id: &str, file: &Path) -> StoredAddOn {
    let manifest = open(file).and_then(|add_on| {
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
        file: file.to_owned(),
    }
}

fn replace(folder: &Path, id: &str, content: &[u8]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let new = path(folder, id, NEW);
    let replaced = write_completely(&new, content)
        .and_then(|()| fs::rename(&new, path(folder, id, EXTENSION)));
    if let Err(cause) = &replaced {
        error!(module = id, kind = ?cause.kind(), "cannot store an add-on");
        // It may not even exist, and disappears with the next start otherwise.
        let _ = fs::remove_file(&new);
    }
    replaced
}

/// Otherwise the next start would delete the data of the add-on that comes now.
fn finish_earlier_removal(folder: &Path, data: &Path, id: &str) -> io::Result<()> {
    let marker = path(folder, id, REMOVED);
    if marker.try_exists()? {
        finish_removal(&marker, data, id)?;
    }
    Ok(())
}

fn finish_removal(marker: &Path, data: &Path, id: &str) -> io::Result<()> {
    match fs::remove_dir_all(data.join(id)) {
        Err(cause) if cause.kind() != io::ErrorKind::NotFound => return Err(cause),
        _ => {}
    }
    fs::remove_file(marker)
}

/// Identifiers contain dots, so nothing in them may be mistaken for the extension.
fn path(folder: &Path, id: &str, extension: &str) -> PathBuf {
    folder.join(format!("{id}.{extension}"))
}

#[cfg(test)]
mod tests;
