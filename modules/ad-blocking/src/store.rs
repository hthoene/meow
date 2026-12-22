//! The files and the compiled rules on disk.

use std::fmt::Write;

use meow_module_api::{
    Result,
    storage::{Scan, Storage, StorageChange},
};
use serde::{Deserialize, Serialize};

use crate::{
    check::hex_digest,
    options::{FileKind, Options},
};

const RECORD: &str = "record/";
const CONTENT: &str = "content/";
const COMPILED: &str = "compiled";
const COMPILED_FROM: &str = "compiled-from";
/// Changes when the same files lead to other compiled rules.
const COMPILER: u32 = 1;

/// What is known about a stored file.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Record {
    /// Identifies the version towards the server.
    pub(crate) etag: Option<String>,
    /// Seconds since 1970 when it was last found to be current.
    pub(crate) checked_at: u64,
    /// Seconds since 1970 when this version arrived.
    pub(crate) changed_at: u64,
    /// Identifies the content.
    pub(crate) digest: String,
    /// Number of rules, 0 for other files.
    pub(crate) rules: usize,
}

pub(crate) fn record(storage: &dyn Storage, id: &str) -> Result<Option<Record>> {
    let stored = storage.get(&format!("{RECORD}{id}"))?;
    Ok(stored.and_then(|json| serde_json::from_slice(&json).ok()))
}

/// Replaces a file and its record together, or only the record.
pub(crate) fn save(
    storage: &dyn Storage,
    id: &str,
    record: &Record,
    content: Option<&[u8]>,
) -> Result<()> {
    let json = serde_json::to_vec(record).unwrap_or_default();
    let mut changes = vec![set(format!("{RECORD}{id}"), json)];
    changes.extend(content.map(|content| set(format!("{CONTENT}{id}"), content.to_owned())));
    storage.apply(changes)
}

pub(crate) fn content(storage: &dyn Storage, id: &str) -> Result<Option<String>> {
    let stored = storage.get(&format!("{CONTENT}{id}"))?;
    Ok(stored.and_then(|content| String::from_utf8(content).ok()))
}

/// Deletes all files whose name `is_known` does not confirm.
pub(crate) fn forget_unknown(storage: &dyn Storage, is_known: impl Fn(&str) -> bool) -> Result<()> {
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

/// Identifies the exact input of the compiled rules. `None` if there are no rules at all.
pub(crate) fn fingerprint(storage: &dyn Storage, options: &Options) -> Result<Option<String>> {
    let mut has_rules = !options.custom_rules.is_empty();
    let mut input = format!("{COMPILER}\n");
    for file in &options.files {
        if let Some(record) = record(storage, &file.id)? {
            // Writing into a string cannot fail.
            let _ = writeln!(input, "{} {}", file.id, record.digest);
            has_rules |= matches!(file.kind, FileKind::Rules { .. });
        }
    }
    input += &options.custom_rules.join("\n");
    Ok(has_rules.then(|| hex_digest(input.as_bytes())))
}

/// The compiled rules, if they belong to `fingerprint`.
pub(crate) fn compiled(storage: &dyn Storage, fingerprint: &str) -> Result<Option<Vec<u8>>> {
    let origin = storage.get(COMPILED_FROM)?;
    if origin.is_some_and(|origin| origin == fingerprint.as_bytes()) {
        storage.get(COMPILED)
    } else {
        Ok(None)
    }
}

pub(crate) fn save_compiled(
    storage: &dyn Storage,
    fingerprint: &str,
    compiled: Vec<u8>,
) -> Result<()> {
    storage.apply(vec![
        set(COMPILED.to_owned(), compiled),
        set(COMPILED_FROM.to_owned(), fingerprint.as_bytes().to_owned()),
    ])
}

fn set(key: String, value: Vec<u8>) -> StorageChange {
    StorageChange::Set { key, value }
}
