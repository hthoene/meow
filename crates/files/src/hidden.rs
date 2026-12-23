//! The folder with the encrypted files of a profile, and where a file lies in it.

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

use crate::{
    key::ProfileKey,
    name::{FoundName, HiddenName},
    protected::sync_folder,
};

const FILES: &str = "data";
const LONG_NAMES: &str = "names";

/// A folder in which all names are hidden. Names that are too long for that are in a second folder,
/// by what stands for them.
#[derive(Debug, Clone)]
pub struct HiddenFolder {
    files: PathBuf,
    long_names: PathBuf,
}

impl HiddenFolder {
    /// The files of the protected profile in this folder.
    pub fn of_profile(folder: &Path) -> Self {
        Self {
            files: folder.join(FILES),
            long_names: folder.join(LONG_NAMES),
        }
    }

    pub fn path(&self) -> &Path {
        &self.files
    }

    /// Where the file with this name lies. `visible` is relative to the folder.
    pub fn hide(&self, key: &ProfileKey, visible: &Path) -> io::Result<PathBuf> {
        let mut path = self.files.clone();
        for part in visible.components() {
            match part {
                Component::Normal(name) => {
                    let name = name.to_str().ok_or(io::ErrorKind::InvalidFilename)?;
                    path.push(self.hide_name(key, name)?);
                }
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(io::ErrorKind::InvalidFilename.into());
                }
            }
        }
        Ok(path)
    }

    /// The name of a file by the one on the disk. None if the file does not belong here.
    pub fn show_name(&self, key: &ProfileKey, hidden: &str) -> Option<String> {
        match FoundName::parse(hidden) {
            FoundName::Encrypted(name) => key.decrypt_name(&name),
            FoundName::Long => {
                let name = fs::read(self.long_names.join(hidden)).ok()?;
                key.decrypt_name(&name)
            }
            FoundName::Foreign => None,
        }
    }

    /// The opposite of [`HiddenFolder::hide`]. `hidden` is relative to the folder as well.
    pub fn show(&self, key: &ProfileKey, hidden: &Path) -> Option<PathBuf> {
        let names = hidden.components().map(|part| match part {
            Component::Normal(name) => self.show_name(key, name.to_str()?),
            _ => None,
        });
        names.collect()
    }

    fn hide_name(&self, key: &ProfileKey, name: &str) -> io::Result<String> {
        match key.hide_name(name)? {
            HiddenName::Complete(hidden) => Ok(hidden),
            HiddenName::Long(hidden) => {
                // A power loss can leave the file without its content.
                if self.show_name(key, &hidden).as_deref() != Some(name) {
                    let path = self.long_names.join(&hidden);
                    create_in_profile(&self.long_names)?;
                    // Others write the same at the same time, so the content appears in one step.
                    let (process, thread) = (std::process::id(), std::thread::current().id());
                    let new = path.with_extension(format!("{process}{thread:?}"));
                    fs::write(&new, key.encrypt_name(name)?)?;
                    fs::rename(new, path)?;
                }
                Ok(hidden)
            }
        }
    }

    /// Returns once all long names are really on the disk.
    pub(crate) fn sync_long_names(&self) -> io::Result<()> {
        let names = match fs::read_dir(&self.long_names) {
            Err(cause) if cause.kind() == io::ErrorKind::NotFound => return Ok(()),
            names => names?,
        };
        for name in names {
            // Windows wants to write for that.
            let file = fs::File::options().write(true).open(name?.path())?;
            file.sync_all()?;
        }
        sync_folder(&self.long_names);
        Ok(())
    }
}

/// Fails if the folder above is gone. A call of Chromium that comes late must not bring back a profile
/// that was moved away or deleted, because an empty one would take the place of the real one.
fn create_in_profile(folder: &Path) -> io::Result<()> {
    match fs::create_dir(folder) {
        Err(cause) if cause.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_lead_there_and_back() {
        let folder = tempfile::tempdir().unwrap();
        let hidden = HiddenFolder::of_profile(folder.path());
        let key = ProfileKey::random().unwrap();
        let long = "y".repeat(230);
        for path in ["a", "Network/Cookies", &format!("IndexedDB/{long}/1.log")] {
            let on_disk = hidden.hide(&key, Path::new(path)).unwrap();
            assert_eq!(on_disk, hidden.hide(&key, Path::new(path)).unwrap());
            let inside = on_disk.strip_prefix(hidden.path()).unwrap();
            assert_eq!(hidden.show(&key, inside).unwrap(), Path::new(path));
        }
        assert!(hidden.hide(&key, Path::new("../x")).is_err());
        assert_eq!(hidden.show_name(&key, "desktop.ini"), None);
    }

    /// A power loss can leave the file with a long name empty.
    #[test]
    fn a_lost_long_name_is_written_again() {
        let folder = tempfile::tempdir().unwrap();
        let hidden = HiddenFolder::of_profile(folder.path());
        let key = ProfileKey::random().unwrap();
        let long = "y".repeat(230);
        let on_disk = hidden.hide_name(&key, &long).unwrap();
        fs::write(hidden.long_names.join(&on_disk), b"").unwrap();
        assert_eq!(hidden.show_name(&key, &on_disk), None);
        hidden.hide(&key, Path::new(&long)).unwrap();
        assert_eq!(hidden.show_name(&key, &on_disk), Some(long));
    }

    #[test]
    fn a_long_name_does_not_bring_back_a_profile() {
        let folder = tempfile::tempdir().unwrap();
        let profile = folder.path().join("profile-1");
        let hidden = HiddenFolder::of_profile(&profile);
        let key = ProfileKey::random().unwrap();
        assert!(hidden.hide(&key, Path::new(&"y".repeat(230))).is_err());
        assert!(!profile.exists());
    }
}
