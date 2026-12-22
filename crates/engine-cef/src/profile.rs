//! Keeps the databases of the profile when Meow returns to an older Chromium.
//!
//! Chromium upgrades its databases, but it cannot go back. An older one silently empties a database it
//! no longer understands, for example the one with addresses, payment cards and search engines. So a
//! new major version starts with a copy of all databases, and an older one takes from it what it could
//! not read otherwise. Everything else stays as it is, because it is newer than the copy.

mod database;

use std::{
    ffi::OsString,
    fs::{self, File, TryLockError},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use tracing::{info, warn};

use database::Schema;

/// Names the major version of Chromium that used the profile last, and is locked while one does.
const USED_BY: &str = "meow-chromium";
/// Databases lie in the profile, in the folder of a user or one level below. Further down are the
/// caches and the data of pages.
const MAX_DEPTH: usize = 3;
/// Unfinished changes, which belong to the database next to them.
const LOGS: [&str; 2] = ["-journal", "-wal"];
/// Afterwards nobody returns, and what the user has deleted since must not live on in the copy.
const MAX_COPY_AGE: Duration = Duration::from_hours(7 * 24);

/// Marks the profile as used for as long as it exists.
#[derive(Debug)]
pub(crate) struct Profile {
    _lock: File,
}

impl Profile {
    /// Prepares the profile for this major version of Chromium. Returns nothing if a browser is using
    /// it already, or if that cannot be found out.
    pub(crate) fn open(folder: &Path, chromium: i32) -> Option<Self> {
        match open(folder, chromium) {
            Ok(lock) => lock.map(|lock| Self { _lock: lock }),
            Err(error) => {
                warn!(%error, "the profile is not protected against older versions");
                None
            }
        }
    }
}

fn open(folder: &Path, chromium: i32) -> io::Result<Option<File>> {
    fs::create_dir_all(folder)?;
    let mut used_by = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(folder.join(USED_BY))?;
    match used_by.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(None),
        Err(TryLockError::Error(error)) => return Err(error),
    }
    let mut last = String::new();
    used_by.read_to_string(&mut last)?;
    let last = last.trim().parse::<i32>().ok();
    let copy = folder.with_extension("before-update");
    match last {
        Some(last) if last < chromium => {
            info!(last, chromium, "copying the databases before the update");
            copy_databases(folder, &copy)?;
        }
        Some(last) if last > chromium => {
            let restored = restore_databases(folder, &copy)?;
            info!(last, chromium, restored, "returned to an older version");
        }
        Some(_) => remove_outdated(&copy)?,
        None => {}
    }
    if last != Some(chromium) {
        used_by.rewind()?;
        used_by.set_len(0)?;
        write!(used_by, "{chromium}")?;
        used_by.sync_all()?;
    }
    Ok(Some(used_by))
}

fn copy_databases(profile: &Path, copy: &Path) -> io::Result<()> {
    let unfinished = copy.with_extension("unfinished");
    remove_folder(&unfinished)?;
    for database in databases(profile)? {
        let target = unfinished.join(&database);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let source = profile.join(&database);
        fs::copy(&source, &target)?;
        for log in LOGS {
            let source = with_suffix(&source, log);
            if source.exists() {
                fs::copy(source, with_suffix(&target, log))?;
            }
        }
    }
    remove_folder(copy)?;
    if unfinished.exists() {
        fs::rename(unfinished, copy)?;
    }
    Ok(())
}

/// Puts back what this version could not read and returns how many databases that were.
fn restore_databases(profile: &Path, copy: &Path) -> io::Result<usize> {
    if !copy.exists() {
        return Ok(0);
    }
    let mut restored = 0;
    for database in databases(copy)? {
        let (saved, current) = (copy.join(&database), profile.join(&database));
        if !current.exists() || is_readable(&current, &saved) {
            continue;
        }
        for log in LOGS {
            remove_file(&with_suffix(&current, log))?;
        }
        fs::rename(&saved, &current)?;
        for log in LOGS {
            let saved = with_suffix(&saved, log);
            if saved.exists() {
                fs::rename(saved, with_suffix(&current, log))?;
            }
        }
        restored += 1;
    }
    remove_folder(copy)?;
    Ok(restored)
}

/// Whether the version of Chromium that wrote `saved` can still read `current`.
fn is_readable(current: &Path, saved: &Path) -> bool {
    let Some(saved) = Schema::read(saved) else {
        // Not versioned, so there is nothing that could be too new.
        return true;
    };
    // The version may still be in the log.
    let has_log = fs::metadata(with_suffix(current, "-wal")).is_ok_and(|log| log.len() > 0);
    !has_log && Schema::read(current).is_some_and(|current| current.readable_from <= saved.version)
}

fn remove_outdated(copy: &Path) -> io::Result<()> {
    let Ok(age) = fs::metadata(copy).and_then(|copy| copy.modified()) else {
        return Ok(());
    };
    if age.elapsed().is_ok_and(|age| age > MAX_COPY_AGE) {
        remove_folder(copy)?;
    }
    Ok(())
}

/// All databases below `folder`, relative to it.
fn databases(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut open = vec![PathBuf::new()];
    while let Some(parent) = open.pop() {
        for entry in fs::read_dir(folder.join(&parent))? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = parent.join(entry.file_name());
            if kind.is_dir() && path.components().count() < MAX_DEPTH {
                open.push(path);
            } else if kind.is_file() && database::is_database(&entry.path()) {
                found.push(path);
            }
        }
    }
    Ok(found)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path);
    name.push(suffix);
    name.into()
}

fn remove_folder(folder: &Path) -> io::Result<()> {
    ignore_missing(fs::remove_dir_all(folder))
}

fn remove_file(file: &Path) -> io::Result<()> {
    ignore_missing(fs::remove_file(file))
}

fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
