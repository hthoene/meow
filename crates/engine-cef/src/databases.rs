//! Keeps the databases of the profile when Meow returns to an older Chromium.
//!
//! Chromium upgrades its databases, but it cannot go back. An older one silently empties a database it
//! no longer understands, for example the one with addresses, payment cards and search engines. So a
//! new major version starts with a copy of all databases, and an older one takes from it what it could
//! not read otherwise. Everything else stays as it is, because it is newer than the copy.

mod schema;

use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use meow_core::EngineFolders;
use meow_files::Files;
use tracing::{info, warn};

use schema::Schema;

/// Names the major version of Chromium that used the profile last.
const USED_BY: &str = "chromium";
const COPY: &str = "before-update";
/// Databases lie in the profile or one level below. Further down are the caches and the data of pages.
const MAX_DEPTH: usize = 2;
/// What the user saved: passwords, addresses, payment cards and search engines.
const KEPT: [&str; 4] = [
    "Login Data",
    "Login Data For Account",
    "Web Data",
    "Account Web Data",
];
/// Unfinished changes, which belong to the database next to them.
const LOGS: [&str; 2] = ["-journal", "-wal"];
/// Afterwards nobody returns, and what the user has deleted since must not live on in the copy.
const MAX_COPY_AGE: Duration = Duration::from_hours(7 * 24);

/// Prepares a profile for this major version of Chromium, before it opens.
pub(crate) fn protect(profile: &EngineFolders, chromium: i32) {
    if let Err(error) = try_protect(profile, chromium) {
        warn!(%error, "the profile is not protected against older versions");
    }
}

fn try_protect(profile: &EngineFolders, chromium: i32) -> io::Result<()> {
    let EngineFolders { files, own, .. } = profile;
    own.create_folder("")?;
    let last = match own.read(USED_BY) {
        Ok(last) => std::str::from_utf8(&last)
            .ok()
            .and_then(|last| last.trim().parse::<i32>().ok()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    match last {
        Some(last) if last < chromium => {
            info!(last, chromium, "copying the databases before the update");
            copy_databases(files, own)?;
        }
        Some(last) if last > chromium => {
            let restored = restore_databases(files, own)?;
            info!(last, chromium, restored, "returned to an older version");
        }
        Some(_) => remove_outdated(own)?,
        None => {}
    }
    if last != Some(chromium) {
        let new = "chromium.new";
        own.write(new, chromium.to_string().as_bytes())?;
        own.rename(new, USED_BY)?;
    }
    Ok(())
}

fn copy_databases(profile: &Files, own: &Files) -> io::Result<()> {
    const UNFINISHED: &str = "before-update.unfinished";
    remove_folder(own, UNFINISHED)?;
    let unfinished = own.folder(UNFINISHED);
    for database in databases(profile)? {
        if let Some(parent) = database.parent() {
            unfinished.create_folder(parent)?;
        }
        profile.copy_to(&database, &unfinished, &database)?;
        for log in LOGS {
            let log = with_suffix(&database, log);
            if profile.exists(&log) {
                profile.copy_to(&log, &unfinished, &log)?;
            }
        }
    }
    remove_folder(own, COPY)?;
    if own.exists(UNFINISHED) {
        own.rename(UNFINISHED, COPY)?;
    }
    Ok(())
}

/// Puts back what this version could not read and returns how many databases that were.
fn restore_databases(profile: &Files, own: &Files) -> io::Result<usize> {
    if !own.exists(COPY) {
        return Ok(0);
    }
    let copy = own.folder(COPY);
    let mut restored = 0;
    for database in databases(&copy)? {
        if !profile.exists(&database) || is_readable(profile, &copy, &database) {
            continue;
        }
        for log in LOGS {
            ignore_missing(profile.remove_file(with_suffix(&database, log)))?;
        }
        copy.move_to(&database, profile, &database)?;
        for log in LOGS {
            let log = with_suffix(&database, log);
            if copy.exists(&log) {
                copy.move_to(&log, profile, &log)?;
            }
        }
        restored += 1;
    }
    remove_folder(own, COPY)?;
    Ok(restored)
}

/// Whether the version of Chromium that wrote `saved` can still read `current`.
fn is_readable(current: &Files, saved: &Files, database: &Path) -> bool {
    let Some(saved) = Schema::read(saved, database) else {
        // Not versioned, so there is nothing that could be too new.
        return true;
    };
    // The version may still be in the log.
    let has_log = current
        .size(with_suffix(database, "-wal"))
        .is_ok_and(|size| size > 0);
    let current = Schema::read(current, database);
    !has_log && current.is_some_and(|current| current.readable_from <= saved.version)
}

fn remove_outdated(own: &Files) -> io::Result<()> {
    let Ok(age) = own.metadata(COPY).and_then(|copy| copy.modified()) else {
        return Ok(());
    };
    if age.elapsed().is_ok_and(|age| age > MAX_COPY_AGE) {
        remove_folder(own, COPY)?;
    }
    Ok(())
}

/// Leaves nothing in the copy that tells which pages the user visited.
pub(crate) fn forget_visited(own: &Files) -> io::Result<()> {
    if !own.exists(COPY) {
        return Ok(());
    }
    let copy = own.folder(COPY);
    for database in databases(&copy)? {
        if KEPT
            .iter()
            .any(|kept| database.as_path() == Path::new(kept))
        {
            continue;
        }
        for log in LOGS {
            ignore_missing(copy.remove_file(with_suffix(&database, log)))?;
        }
        copy.remove_file(&database)?;
    }
    Ok(())
}

/// All databases below `folder`, relative to it.
fn databases(folder: &Files) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut open = vec![PathBuf::new()];
    while let Some(parent) = open.pop() {
        for entry in folder.entries(&parent)? {
            let path = parent.join(entry.name);
            if entry.is_folder && path.components().count() < MAX_DEPTH {
                open.push(path);
            } else if !entry.is_folder && schema::is_database(folder, &path) {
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

fn remove_folder(files: &Files, folder: &str) -> io::Result<()> {
    ignore_missing(files.remove_folder(folder))
}

fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests;
