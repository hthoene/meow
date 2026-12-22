//! File operations that survive a crash and a busy virus scanner.

use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Write},
    path::Path,
    thread,
    time::Duration,
};

use crate::error::{Error, IoContext};

/// Replaces the file in one step, so that readers see either the old or the new content.
pub(crate) fn write_atomically(path: &Path, content: &[u8]) -> Result<(), Error> {
    let new = path.with_extension("new");
    let mut file = File::create(&new).at(&new)?;
    file.write_all(content).at(&new)?;
    file.sync_all().at(&new)?;
    drop(file);
    retry(|| fs::rename(&new, path)).at(path)
}

/// Windows refuses to replace a file while a virus scanner looks at it, which takes a moment.
fn retry(mut operation: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for _ in 0..10 {
        match operation() {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                thread::sleep(Duration::from_millis(30));
            }
            result => return result,
        }
    }
    operation()
}

pub(crate) fn read_if_exists(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    match fs::read(path) {
        Ok(content) => Ok(Some(content)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).at(path),
    }
}

pub(crate) fn remove_if_exists(path: &Path) -> Result<(), Error> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error).at(path),
        _ => Ok(()),
    }
}

/// Size of a file, or `None` if it does not exist.
pub(crate) fn size_bytes(path: &Path) -> Option<u64> {
    fs::metadata(path).ok().map(|metadata| metadata.len())
}

/// Opens a file that only carries a lock. The system releases the lock when its process ends.
pub(crate) fn open_lock(path: &Path) -> Result<File, Error> {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .at(path)
}

/// Returns the locked file, or `None` if someone else holds the lock.
pub(crate) fn try_lock(path: &Path) -> Result<Option<File>, Error> {
    let file = open_lock(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error).at(path),
    }
}

#[cfg(unix)]
pub(crate) fn make_executable(path: &Path) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).at(path)
}

#[cfg(not(unix))]
#[expect(clippy::unnecessary_wraps, reason = "same signature on every system")]
pub(crate) fn make_executable(_path: &Path) -> Result<(), Error> {
    Ok(())
}
