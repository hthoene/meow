//! A profile with a password on the disk, and the steps that lead there and back.
//!
//! Each step replaces a folder or file as a whole. After a crash, [`ProtectedFolder::recover`] finds
//! either the readable profile or the protected one complete, and removes the other one. That can be
//! interrupted as well, so it never takes a folder for complete that it may have begun to remove.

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

    /// Whether the files of the profile could not be brought to their place. It would open empty and save
    /// nothing. [`ProtectedFolder::recover`] tries it again.
    pub fn is_displaced(&self) -> bool {
        if self.exists() {
            return false;
        }
        let has_place = self.readable.is_dir();
        self.readable.is_file()
            || self.waiting_folder().exists()
            || !has_place && self.old_folder().exists()
    }

    /// Whether a readable copy of a protected profile could not be removed. There is one for a moment
    /// while the profile is converted.
    pub fn has_readable_rest(&self) -> bool {
        let rest = [self.waiting_folder(), self.new_folder()];
        self.exists() && (self.readable.is_dir() || rest.iter().any(|path| path.exists()))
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
        let result = self.clear_and_block().map_err(Into::into).and_then(|()| {
            let files = begin(&new, password)?;
            convert(&Files::readable(waiting.clone()), &files, progress)?;
            self.finish_protection(&new)?;
            Ok(files)
        });
        match result {
            Ok(files) => {
                self.remove_rest_later();
                Ok(self.locate(files))
            }
            Err(cause) => {
                self.settle()?;
                self.remove_rest_later();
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
                take(&new, &self.waiting_folder())
            })
            .map_err(Into::into);
        self.settle()?;
        self.remove_rest_later();
        result
    }

    /// Finishes or reverts what a crash interrupted. Nobody may use the profile.
    pub fn recover(&self) -> io::Result<()> {
        self.settle()?;
        self.remove_rest()
    }

    /// Brings the complete profile to its place.
    fn settle(&self) -> io::Result<()> {
        let (waiting, old) = (self.waiting_folder(), self.old_folder());
        // A readable profile gets to its place only after it was complete. The old one is only a rest
        // then, and parts of it may be gone.
        if old.exists() && !waiting.exists() && !self.exists() && !self.readable.is_dir() {
            take(&old, &self.protected)?;
        }
        if self.exists() {
            return self.clear_and_block();
        }
        if waiting.exists() {
            if let Err(cause) = replace(&waiting, &self.readable) {
                // Otherwise the profile would open without its files.
                self.clear_and_block()?;
                return Err(cause);
            }
        } else if self.readable.is_file() {
            repeat_while_in_use(|| remove(&self.readable))?;
        }
        if let Some(folder) = self.readable.parent() {
            sync_folder(folder);
        }
        Ok(())
    }

    /// Removes everything that is left besides the profile in its place.
    fn remove_rest(&self) -> io::Result<()> {
        let rest = [self.waiting_folder(), self.new_folder(), self.old_folder()];
        rest.iter()
            .map(|path| remove(path))
            .fold(Ok(()), Result::and)
    }

    /// Does not give up at once, because the rest can be readable. If it fails, the next
    /// [`ProtectedFolder::recover`] does it.
    fn remove_rest_later(&self) {
        if let Err(cause) = repeat_while_in_use(|| self.remove_rest()) {
            warn!(kind = ?cause.kind(), "old files of a profile stay until the next start");
        }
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
        take(new, &self.protected)?;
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

    /// Like [`ProtectedFolder::block_readable`], for a profile that is somewhere else. A folder in its
    /// place is only what Chromium created there after the profile was moved away.
    fn clear_and_block(&self) -> io::Result<()> {
        // A file in the place of this folder stays there, so waiting for its end would be in vain.
        create_parent(&self.readable)?;
        repeat_while_in_use(|| {
            if self.readable.is_dir() {
                remove(&self.readable)?;
            }
            self.block_readable()
        })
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
    repeat_while_in_use(|| fs::rename(from, to))
}

/// Like [`take`], but removes what is at the new place. Someone who still uses the profile can create a
/// folder there as soon as nothing is in the way.
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    repeat_while_in_use(|| {
        remove(to)?;
        fs::rename(from, to)
    })
}

fn repeat_while_in_use(action: impl Fn() -> io::Result<()>) -> io::Result<()> {
    const PATIENCE: Duration = Duration::from_secs(30);
    let start = Instant::now();
    loop {
        match action() {
            Err(cause) if is_in_use(&cause) && start.elapsed() < PATIENCE => {
                thread::sleep(Duration::from_millis(100));
            }
            result => return result,
        }
    }
}

fn is_in_use(cause: &io::Error) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    match cause.kind() {
        // Someone was faster and created something at this place.
        io::ErrorKind::DirectoryNotEmpty | io::ErrorKind::AlreadyExists => true,
        io::ErrorKind::PermissionDenied => cfg!(windows),
        _ => cfg!(windows) && cause.raw_os_error() == Some(SHARING_VIOLATION),
    }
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

#[cfg(test)]
mod tests;
