//! The data of one module on the disk.
//!
//! Every value is a file of its own, and an index leads from the keys to them. A change writes new
//! files first and then replaces the index in one step, so it is complete or absent after a crash.

use std::{
    collections::{BTreeMap, HashSet},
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

use super::allowance::{Allowance, ENTRY_BYTES, Kept};

const INDEX: &str = "index.json";
const VALUES: &str = "values";
const OWN_FILES: &str = "files";

/// Values by the names of their files.
type NewValues = BTreeMap<u64, Vec<u8>>;

pub(crate) struct ModuleStorage {
    folder: Files,
    allowance: Allowance,
    access: Mutex<Access>,
}

#[derive(Default)]
enum Access {
    /// The index is loaded with the first use.
    #[default]
    Unused,
    Open(Index, Kept),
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
    pub(crate) fn new(folder: Files, allowance: Allowance) -> Self {
        Self {
            folder,
            allowance,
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
        self.with_access(|index, kept| {
            let mut next = index.clone();
            let values = plan(&mut next, changes)?;
            let former = kept.content_bytes();
            let size = self.size_after(former, index, &next, &values);
            kept.resize(size)?;
            let saved = self.write(&values).and_then(|()| self.save(&next));
            let (outdated, result) = match saved {
                Ok(()) => (unused(index, &next), Ok(())),
                Err(cause) => {
                    kept.set(former);
                    (unused(&next, index), Err(cause.into()))
                }
            };
            for (_, file) in outdated {
                // What is left over disappears with the next start.
                let _ = self.folder.remove_file(path(file));
            }
            if result.is_ok() {
                *index = next;
            }
            result
        })
    }

    /// How much there is after a change. Without a limit, nobody needs to know.
    fn size_after(&self, size: usize, old: &Index, new: &Index, values: &NewValues) -> usize {
        if !self.allowance.is_limited() {
            return 0;
        }
        let removed = unused(old, new).into_iter();
        let removed: usize = removed.map(|(key, file)| self.stored_size(key, file)).sum();
        let added = unused(new, old).into_iter().map(|(key, file)| {
            let value = values.get(&file).map_or(0, Vec::len);
            entry_size(key, value)
        });
        size.saturating_sub(removed).saturating_add(added.sum())
    }

    fn stored_size(&self, key: &str, file: u64) -> usize {
        let size = self.folder.size(path(file)).unwrap_or_default();
        entry_size(key, usize::try_from(size).unwrap_or(usize::MAX))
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

    fn write(&self, values: &NewValues) -> io::Result<()> {
        if !values.is_empty() {
            self.folder.create_folder(VALUES)?;
        }
        values
            .iter()
            .try_for_each(|(file, value)| self.folder.write_through(path(*file), value))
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
        self.with_access(|index, _| action(index))
    }

    fn with_access<T>(&self, action: impl FnOnce(&mut Index, &mut Kept) -> Result<T>) -> Result<T> {
        let mut access = self.lock();
        if matches!(*access, Access::Unused) {
            let index = self.load()?;
            let size = self.size_of_all(&index);
            *access = Access::Open(index, self.allowance.count(size));
        }
        match &mut *access {
            Access::Open(index, kept) => action(index, kept),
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

    fn size_of_all(&self, index: &Index) -> usize {
        if !self.allowance.is_limited() {
            return 0;
        }
        let files = index.files.iter();
        files.map(|(key, file)| self.stored_size(key, *file)).sum()
    }

    /// Removes files that a crash left behind.
    fn remove_leftovers(&self, index: &Index) {
        let used: HashSet<String> = index.files.values().map(u64::to_string).collect();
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

/// Applies changes to an index. Returns the values that have to be written for it.
fn plan(index: &mut Index, changes: Vec<StorageChange>) -> io::Result<NewValues> {
    let mut values = NewValues::new();
    for change in changes {
        let former = match change {
            StorageChange::Set { key, value } => {
                let file = index.next;
                index.next += 1;
                values.insert(file, value);
                index.files.insert(key, file)
            }
            StorageChange::Remove { key } => index.files.remove(&key),
            _ => return Err(io::ErrorKind::Unsupported.into()),
        };
        // A later change can replace an earlier one.
        former.and_then(|file| values.remove(&file));
    }
    Ok(values)
}

/// Files of `old` that `new` no longer has, with their keys.
fn unused<'a>(old: &'a Index, new: &Index) -> Vec<(&'a str, u64)> {
    let has = |key: &String, file: &u64| new.files.get(key) == Some(file);
    let files = old.files.iter().filter(|(key, file)| !has(key, file));
    files.map(|(key, file)| (&**key, *file)).collect()
}

const fn entry_size(key: &str, value: usize) -> usize {
    value.saturating_add(key.len() + ENTRY_BYTES)
}

#[cfg(test)]
mod tests;
