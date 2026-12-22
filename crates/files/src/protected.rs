//! A profile with a password on the disk, and the steps that lead there and back.
//!
//! Each step replaces a folder or file as a whole. After a crash, [`ProtectedFolder::recover`] finds
//! either the readable profile or the protected one complete, and removes the other one.

use std::{
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use tracing::warn;

use crate::{
    convert::{Progress, convert},
    files::{Encryption, Files},
    hidden::HiddenFolder,
    key::ProfileKey,
    password::{LockedKey, PasswordError},
};

const KEY: &str = "key";

/// Where a profile lies with and without a password. It has one exactly if the protected folder exists.
#[derive(Debug, Clone)]
pub struct ProtectedFolder {
    /// The path that Chromium knows.
    readable: PathBuf,
    protected: PathBuf,
}

impl ProtectedFolder {
    pub fn new(readable: PathBuf, protected: PathBuf) -> Self {
        Self {
            readable,
            protected,
        }
    }

    pub fn exists(&self) -> bool {
        self.protected.exists()
    }

    /// The folder with the files, encrypted or not.
    pub fn used_path(&self) -> &Path {
        if self.exists() {
            &self.protected
        } else {
            &self.readable
        }
    }

    /// Everything that may be left of the profile, for removing it.
    pub fn all_paths(&self) -> [PathBuf; 5] {
        [
            self.protected.clone(),
            self.new_folder(),
            self.old_folder(),
            self.waiting_folder(),
            self.readable.clone(),
        ]
    }

    /// Creates an empty profile with a password.
    pub fn create(&self, password: &str) -> Result<Files, PasswordError> {
        let new = self.new_folder();
        remove(&new)?;
        let files = begin(&new, password)?;
        self.finish_protection(&new)?;
        self.block_readable()?;
        Ok(self.locate(files))
    }

    pub fn unlock(&self, password: &str) -> Result<Files, PasswordError> {
        let key = self.locked_key()?.unlock(password)?;
        self.block_readable()?;
        Ok(encrypted_files(&self.protected, key))
    }

    /// The files stay as they are, because only their key is encrypted with the password.
    pub fn change_password(&self, current: &str, new: &str) -> Result<(), PasswordError> {
        let key = self.locked_key()?.unlock(current)?;
        store_key(&self.protected, &key, new)
    }

    /// Encrypts a readable profile. An error leaves it as it was. Whoever uses it must have closed its
    /// files, or will do so soon on Windows.
    pub fn protect(&self, password: &str, progress: &Progress) -> Result<Files, PasswordError> {
        self.recover()?;
        let (new, waiting) = (self.new_folder(), self.waiting_folder());
        create_parent(&waiting)?;
        take(&self.readable, &waiting)?;
        let result = self.block_readable().map_err(Into::into).and_then(|()| {
            let files = begin(&new, password)?;
            convert(&Files::readable(waiting.clone()), &files, progress)?;
            self.finish_protection(&new)?;
            Ok(files)
        });
        match result {
            Ok(files) => {
                remove_later(&waiting);
                Ok(self.locate(files))
            }
            Err(cause) => {
                self.recover()?;
                Err(cause)
            }
        }
    }

    /// Makes a protected profile readable again. Otherwise like [`ProtectedFolder::protect`].
    pub fn unprotect(&self, password: &str, progress: &Progress) -> Result<(), PasswordError> {
        let key = self.locked_key()?.unlock(password)?;
        self.recover()?;
        let (new, old) = (self.new_folder(), self.old_folder());
        take(&self.protected, &old)?;
        let result = fs::create_dir(&new)
            .and_then(|()| {
                let files = Files::readable(new.clone());
                convert(&encrypted_files(&old, key), &files, progress)?;
                sync_folder(&new);
                // From here on, the readable files count.
                fs::rename(&new, self.waiting_folder())
            })
            .map_err(Into::into);
        self.recover()?;
        result
    }

    /// Finishes or reverts what a crash interrupted. Nobody may use the profile.
    pub fn recover(&self) -> io::Result<()> {
        let (waiting, old) = (self.waiting_folder(), self.old_folder());
        remove(&self.new_folder())?;
        if old.exists() && !waiting.exists() && !self.exists() {
            fs::rename(&old, &self.protected)?;
        }
        if self.exists() {
            remove(&waiting)?;
            if self.readable.is_dir() {
                remove(&self.readable)?;
            }
            self.block_readable()?;
        } else {
            if waiting.exists() {
                remove(&self.readable)?;
                fs::rename(waiting, &self.readable)?;
            } else if self.readable.is_file() {
                remove(&self.readable)?;
            }
            if let Some(folder) = self.readable.parent() {
                sync_folder(folder);
            }
        }
        // Only now, because the readable files have to be in their place.
        remove(&old)
    }

    fn locked_key(&self) -> Result<LockedKey, PasswordError> {
        let content = fs::read(self.protected.join(KEY)).map_err(|cause| match cause.kind() {
            io::ErrorKind::NotFound => PasswordError::Damaged,
            _ => cause.into(),
        })?;
        serde_json::from_slice(&content).map_err(|_| PasswordError::Damaged)
    }

    /// From here on, the encrypted files count.
    fn finish_protection(&self, new: &Path) -> io::Result<()> {
        sync_folder(new);
        fs::rename(new, &self.protected)?;
        if let Some(folder) = self.protected.parent() {
            sync_folder(folder);
        }
        Ok(())
    }

    /// The same files at their final place.
    fn locate(&self, files: Files) -> Files {
        match files.encryption() {
            Some(encryption) => encrypted_files(&self.protected, encryption.key.clone()),
            None => files,
        }
    }

    /// Puts an empty file where Chromium expects the folder of the profile.
    fn block_readable(&self) -> io::Result<()> {
        if self.readable.is_file() {
            return Ok(());
        }
        create_parent(&self.readable)?;
        fs::File::create_new(&self.readable).map(drop)
    }

    /// A converted profile that is not complete yet.
    fn new_folder(&self) -> PathBuf {
        self.protected.with_extension("new")
    }

    /// An encrypted profile that becomes readable. It counts unless there is a readable one.
    fn old_folder(&self) -> PathBuf {
        self.protected.with_extension("old")
    }

    /// A complete readable profile that is not in its place. It counts unless there is a protected one.
    fn waiting_folder(&self) -> PathBuf {
        self.protected.with_extension("readable")
    }
}

fn begin(folder: &Path, password: &str) -> Result<Files, PasswordError> {
    fs::create_dir_all(HiddenFolder::of_profile(folder).path())?;
    let key = ProfileKey::random()?;
    store_key(folder, &key, password)?;
    Ok(encrypted_files(folder, key))
}

fn encrypted_files(folder: &Path, key: ProfileKey) -> Files {
    let folder = HiddenFolder::of_profile(folder);
    Files::encrypted(Encryption { folder, key })
}

fn store_key(folder: &Path, key: &ProfileKey, password: &str) -> Result<(), PasswordError> {
    let locked = LockedKey::lock(key, password)?;
    let content = serde_json::to_vec(&locked).map_err(io::Error::from)?;
    let files = Files::readable(folder.to_owned());
    let new = "key.new";
    files.write_through(new, &content)?;
    files.rename(new, KEY)?;
    sync_folder(folder);
    Ok(())
}

/// Moves a folder away so that nobody can open its files any more. Windows refuses it as long as one is
/// open, and other programs often look at new files for a moment.
fn take(from: &Path, to: &Path) -> io::Result<()> {
    const PATIENCE: Duration = Duration::from_secs(30);
    let start = Instant::now();
    loop {
        match fs::rename(from, to) {
            Err(cause) if is_in_use(&cause) && start.elapsed() < PATIENCE => {
                thread::sleep(Duration::from_millis(100));
            }
            result => return result,
        }
    }
}

fn is_in_use(cause: &io::Error) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    cfg!(windows)
        && (cause.kind() == io::ErrorKind::PermissionDenied
            || cause.raw_os_error() == Some(SHARING_VIOLATION))
}

fn create_parent(path: &Path) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)
}

/// Makes sure that renamed files stay renamed after a power loss. Windows does that on its own and
/// does not let anyone open a folder.
pub(crate) fn sync_folder(folder: &Path) {
    if let Ok(folder) = fs::File::open(folder)
        && let Err(cause) = folder.sync_all()
    {
        warn!(kind = ?cause.kind(), "a folder may not be on the disk yet");
    }
}

/// Removes a file or folder if there is one.
fn remove(path: &Path) -> io::Result<()> {
    let removed = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    match removed {
        Err(cause) if cause.kind() != io::ErrorKind::NotFound => Err(cause),
        _ => Ok(()),
    }
}

/// Removes what is left over. If that fails, the next [`ProtectedFolder::recover`] does it.
fn remove_later(path: &Path) {
    if let Err(cause) = remove(path) {
        warn!(kind = ?cause.kind(), "old files of a profile stay until the next start");
    }
}

#[cfg(test)]
mod tests;
