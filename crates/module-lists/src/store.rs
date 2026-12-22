//! The files on disk, each with what is known about it.

use meow_module_api::{
    Result,
    storage::{Scan, Storage, StorageChange},
};
use serde::{Deserialize, Serialize};

const RECORD: &str = "record/";
const CONTENT: &str = "content/";

/// What is known about a stored file.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    /// Identifies the version towards the server.
    pub(crate) etag: Option<String>,
    /// The date of the version, for servers that do not identify it.
    pub(crate) last_modified: Option<String>,
    /// Seconds since 1970 when it was last found to be current.
    pub(crate) checked_at: u64,
    /// Seconds since 1970 when this version arrived.
    pub(crate) changed_at: u64,
    /// Identifies the content.
    pub digest: String,
    /// Number of entries, 0 for files that are no list.
    #[serde(alias = "rules")]
    pub(crate) entries: usize,
}

pub fn record(storage: &dyn Storage, id: &str) -> Result<Option<Record>> {
    let stored = storage.get(&format!("{RECORD}{id}"))?;
    Ok(stored.and_then(|json| serde_json::from_slice(&json).ok()))
}

/// Replaces a file and its record together, or only the record.
pub(crate) fn save(
    storage: &dyn Storage,
    id: &str,
    record: &Record,
    content: Option<Vec<u8>>,
) -> Result<()> {
    let set = |key, value| StorageChange::Set { key, value };
    let json = serde_json::to_vec(record).unwrap_or_default();
    let mut changes = vec![set(format!("{RECORD}{id}"), json)];
    changes.extend(content.map(|content| set(format!("{CONTENT}{id}"), content)));
    storage.apply(changes)
}

/// What the file was accepted with.
pub fn content(storage: &dyn Storage, id: &str) -> Result<Option<Vec<u8>>> {
    storage.get(&format!("{CONTENT}{id}"))
}

/// Deletes all files whose name `is_known` does not confirm.
pub fn forget_unknown(storage: &dyn Storage, is_known: impl Fn(&str) -> bool) -> Result<()> {
    let mut changes = Vec::new();
    for (key, _) in storage.scan(Scan::new().prefix(RECORD))? {
        let id = key.strip_prefix(RECORD).unwrap_or_default();
        if !is_known(id) {
            changes.push(StorageChange::Remove {
                key: format!("{CONTENT}{id}"),
            });
            changes.push(StorageChange::Remove { key });
        }
    }
    if changes.is_empty() {
        return Ok(());
    }
    storage.apply(changes)
}
