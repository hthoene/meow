//! The data of one module on the disk.
//!
//! Every value is a file of its own, and an index leads from the keys to them. A change writes new
//! files first and then replaces the index in one step, so it is complete or absent after a crash.

use std::{
    collections::BTreeMap,
    io,
    ops::Bound,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

use meow_files::Files;
use meow_module_api::{
    Error, ErrorKind, Result, StartReason,
    storage::{Scan, StorageChange},
};
use serde::{Deserialize, Serialize};

const INDEX: &str = "index.json";
const VALUES: &str = "values";
const OWN_FILES: &str = "files";

pub(crate) struct ModuleStorage {
    folder: Files,
    access: Mutex<Access>,
}

#[derive(Default)]
enum Access {
    /// The index is loaded with the first use.
    #[default]
    Unused,
    Open(Index),
    Closed,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Index {
    /// Version of the module that ran last.
    version: Option<String>,
    /// Name of the next file.
    next: u64,
    files: BTreeMap<String, u64>,
}

impl ModuleStorage {
    pub(crate) fn new(folder: Files) -> Self {
        Self {
            folder,
            access: Mutex::default(),
        }
    }

    /// Waits for a running change and refuses all later ones. Work in the background may outlive the
    /// module, but must not write into a folder that is being removed or belongs to the next start.
    pub(crate) fn close(&self) {
        *self.lock() = Access::Closed;
    }

    /// How a module with this version starts, compared with the last time.
    pub(crate) fn start_reason(&self, version: &str) -> Result<StartReason> {
        self.with_index(|index| {
            Ok(match &index.version {
                None => StartReason::Installed,
                Some(last) if last == version => StartReason::Normal,
                Some(last) => StartReason::Updated { from: last.clone() },
            })
        })
    }

    /// Remembers that the module has started with this version.
    pub(crate) fn confirm_start(&self, version: &str) -> Result<()> {
        self.with_index(|index| {
            if index.version.as_deref() == Some(version) {
                return Ok(());
            }
            let mut next = index.clone();
            next.version = Some(version.to_owned());
            self.save(&next)?;
            *index = next;
            Ok(())
        })
    }

    pub(crate) fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
        self.with_index(|index| {
            let file = index.files.get(key);
            Ok(file.map(|file| self.read(*file)).transpose()?)
        })
    }

    pub(crate) fn scan(&self, scan: &Scan) -> Result<Vec<(String, Vec<u8>)>> {
        let after = scan.after.as_ref();
        self.with_index(|index| {
            let start = after.filter(|_| !scan.reverse);
            let end = after.filter(|_| scan.reverse);
            let bounds = (
                start.map_or(Bound::Unbounded, Bound::Excluded),
                end.map_or(Bound::Unbounded, Bound::Excluded),
            );
            // A start at or behind the end is no valid range, but only one of them is ever set.
            let mut entries: Vec<_> = index
                .files
                .range::<String, _>(bounds)
                .filter(|(key, _)| key.starts_with(&scan.prefix))
                .collect();
            if scan.reverse {
                entries.reverse();
            }
            let limit = scan.limit.and_then(|limit| usize::try_from(limit).ok());
            entries.truncate(limit.unwrap_or(usize::MAX));
            let read = |(key, file): (&String, &u64)| Ok((key.clone(), self.read(*file)?));
            entries.into_iter().map(read).collect()
        })
    }

    pub(crate) fn apply(&self, changes: Vec<StorageChange>) -> Result<()> {
        self.with_index(|index| {
            let mut next = index.clone();
            let saved = self.write(&mut next, changes).and_then(|()| {
                self.save(&next)?;
                Ok(())
            });
            let (outdated, result) = match saved {
                Ok(()) => (unused(index, &next), Ok(())),
                Err(cause) => (unused(&next, index), Err(cause.into())),
            };
            for file in outdated {
                // What is left over disappears with the next start.
                let _ = self.folder.remove_file(path(file));
            }
            if result.is_ok() {
                *index = next;
            }
            result
        })
    }

    /// A folder that belongs to the module alone. In a protected profile, the module would leave
    /// readable files there.
    pub(crate) fn directory(&self) -> Result<PathBuf> {
        self.with_index(|_| {
            if self.folder.encryption().is_some() {
                return Err(Error::unsupported("a folder in a protected profile"));
            }
            self.folder.create_folder(OWN_FILES)?;
            Ok(self.folder.path(OWN_FILES)?)
        })
    }

    fn write(&self, index: &mut Index, changes: Vec<StorageChange>) -> io::Result<()> {
        for change in changes {
            match change {
                StorageChange::Set { key, value } => {
                    let file = index.next;
                    index.next += 1;
                    index.files.insert(key, file);
                    self.folder.create_folder(VALUES)?;
                    self.folder.write_through(path(file), &value)?;
                }
                StorageChange::Remove { key } => drop(index.files.remove(&key)),
                _ => return Err(io::ErrorKind::Unsupported.into()),
            }
        }
        Ok(())
    }

    fn save(&self, index: &Index) -> io::Result<()> {
        self.folder.create_folder("")?;
        let temporary = "index.tmp";
        self.folder
            .write_through(temporary, &serde_json::to_vec(index)?)?;
        self.folder.rename(temporary, INDEX)
    }

    fn read(&self, file: u64) -> io::Result<Vec<u8>> {
        self.folder.read(path(file))
    }

    fn with_index<T>(&self, action: impl FnOnce(&mut Index) -> Result<T>) -> Result<T> {
        let mut access = self.lock();
        if matches!(*access, Access::Unused) {
            *access = Access::Open(self.load()?);
        }
        match &mut *access {
            Access::Open(index) => action(index),
            Access::Unused | Access::Closed => {
                Err(Error::new(ErrorKind::Interrupted, "the module has ended"))
            }
        }
    }

    fn lock(&self) -> MutexGuard<'_, Access> {
        self.access.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn load(&self) -> Result<Index> {
        let index = match self.folder.read(INDEX) {
            // Starting over with an unreadable index would delete everything the module has.
            Ok(text) => serde_json::from_slice(&text).map_err(io::Error::from)?,
            Err(cause) if cause.kind() == io::ErrorKind::NotFound => Index::default(),
            Err(cause) => return Err(cause.into()),
        };
        self.remove_leftovers(&index);
        Ok(index)
    }

    /// Removes files that a crash left behind.
    fn remove_leftovers(&self, index: &Index) {
        let used: Vec<String> = index.files.values().map(u64::to_string).collect();
        let files = self.folder.entries(VALUES).unwrap_or_default();
        for file in files.into_iter().filter(|file| !used.contains(&file.name)) {
            // It is tried again with the next start.
            let _ = self
                .folder
                .remove_file(PathBuf::from(VALUES).join(file.name));
        }
    }
}

fn path(file: u64) -> PathBuf {
    PathBuf::from(VALUES).join(file.to_string())
}

/// Files of `old` that `new` no longer has.
fn unused(old: &Index, new: &Index) -> Vec<u64> {
    let kept: Vec<_> = new.files.values().collect();
    let files = old.files.values();
    files.filter(|file| !kept.contains(file)).copied().collect()
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            Self(env::temp_dir().join(format!("meow-storage-{name}-{}", process::id())))
        }

        fn open(&self) -> ModuleStorage {
            ModuleStorage::new(Files::readable(self.0.clone()))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn set(key: &str, value: &str) -> StorageChange {
        StorageChange::Set {
            key: key.to_owned(),
            value: value.into(),
        }
    }

    fn keys(storage: &ModuleStorage, scan: &Scan) -> Vec<String> {
        let entries = storage.scan(scan).unwrap();
        entries.into_iter().map(|(key, _)| key).collect()
    }

    #[test]
    fn nothing_is_written_after_the_end() {
        let folder = Folder::new("end");
        let storage = folder.open();
        storage.apply(vec![set("a", "1")]).unwrap();
        storage.close();
        fs::remove_dir_all(&folder.0).unwrap();
        assert!(storage.apply(vec![set("b", "2")]).is_err());
        assert!(storage.directory().is_err());
        assert!(!folder.0.exists());
        fs::create_dir(&folder.0).unwrap();
    }

    #[test]
    fn values_survive_a_restart_and_replaced_files_disappear() {
        let folder = Folder::new("restart");
        let storage = folder.open();
        storage.apply(vec![set("a", "1"), set("b", "2")]).unwrap();
        let remove = StorageChange::Remove {
            key: "b".to_owned(),
        };
        storage.apply(vec![set("a", "3"), remove]).unwrap();

        let storage = folder.open();
        assert_eq!(storage.get("a").unwrap().as_deref(), Some(b"3".as_slice()));
        assert_eq!(storage.get("b").unwrap(), None);
        assert_eq!(fs::read_dir(folder.0.join(VALUES)).unwrap().count(), 1);
    }

    #[test]
    fn a_failed_change_leaves_everything_as_it_was() {
        let folder = Folder::new("failure");
        let storage = folder.open();
        storage.apply(vec![set("a", "1")]).unwrap();
        // The index cannot be replaced while a folder has its name.
        fs::remove_file(folder.0.join(INDEX)).unwrap();
        fs::create_dir_all(folder.0.join(INDEX).join("x")).unwrap();

        storage
            .apply(vec![set("a", "2"), set("b", "2")])
            .unwrap_err();
        assert_eq!(storage.get("a").unwrap().as_deref(), Some(b"1".as_slice()));
        assert_eq!(storage.get("b").unwrap(), None);
    }

    #[test]
    fn scans_continue_in_both_directions() {
        let folder = Folder::new("scan");
        let storage = folder.open();
        let entries = ["a/1", "a/2", "a/3", "b/1"].map(|key| set(key, ""));
        storage.apply(entries.into()).unwrap();

        let scan = Scan::new().prefix("a/").limit(2u32);
        assert_eq!(keys(&storage, &scan), ["a/1", "a/2"]);
        let next = scan.clone().after("a/2".to_owned());
        assert_eq!(keys(&storage, &next), ["a/3"]);
        assert_eq!(keys(&storage, &scan.reverse(true)), ["a/3", "a/2"]);
    }

    #[test]
    fn a_module_learns_about_its_first_start_and_updates() {
        let folder = Folder::new("version");
        let storage = folder.open();
        assert_eq!(storage.start_reason("1.0").unwrap(), StartReason::Installed);
        storage.confirm_start("1.0").unwrap();
        assert_eq!(storage.start_reason("1.0").unwrap(), StartReason::Normal);
        let updated = StartReason::Updated {
            from: "1.0".to_owned(),
        };
        assert_eq!(folder.open().start_reason("1.1").unwrap(), updated);
    }
}
