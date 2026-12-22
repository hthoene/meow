//! Data a module keeps.

use std::path::PathBuf;

use crate::error::{Error, Result};

/// One step of [`Storage::apply`].
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StorageChange {
    /// Creates or replaces an entry.
    Set {
        /// Key.
        key: String,
        /// Content.
        value: Vec<u8>,
    },
    /// Removes an entry if it exists.
    Remove {
        /// Key.
        key: String,
    },
}

redacted_debug!(StorageChange);

record! {
    /// Selects entries for [`Storage::scan`].
    #[derive(Default)]
    pub struct Scan {
        ;
        /// Only keys that begin with this.
        prefix: String,
        /// Only keys after this one, to continue an earlier scan.
        after: Option<String>,
        /// From the last key to the first. `after` then means before this key.
        reverse: bool,
        /// Largest number of entries, unlimited by default.
        limit: Option<u32>,
    }
}

/// An ordered key-value store that belongs to the module alone and survives restarts and updates.
///
/// Every write is complete or absent after a crash. Keys are ordered by their bytes, so a key that begins
/// with a zero-padded time can be read chronologically. For passwords or keys, use the platform's own
/// store, not this one.
pub trait Storage {
    /// Reads one entry.
    fn get(&self, key: &str) -> Result<Option<Vec<u8>>>;

    /// Reads several entries in order.
    fn scan(&self, scan: Scan) -> Result<Vec<(String, Vec<u8>)>>;

    /// Writes all changes, or none of them if one fails.
    fn apply(&self, changes: Vec<StorageChange>) -> Result<()>;

    /// Creates or replaces one entry.
    fn set(&self, key: &str, value: &[u8]) -> Result<()> {
        self.apply(vec![StorageChange::Set {
            key: key.to_owned(),
            value: value.to_owned(),
        }])
    }

    /// Removes one entry if it exists.
    fn remove(&self, key: &str) -> Result<()> {
        self.apply(vec![StorageChange::Remove {
            key: key.to_owned(),
        }])
    }

    /// A folder for own files such as a database. Only for modules built into Meow.
    fn directory(&self) -> Result<PathBuf> {
        Err(Error::unsupported("a storage folder"))
    }
}
