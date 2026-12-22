//! The compiled rules on disk.

use std::fmt::Write;

use meow_module_api::{
    Result,
    storage::{Storage, StorageChange},
};
use meow_module_lists::{hex_digest, record};

use crate::options::{FileKind, Options};

const COMPILED: &str = "compiled";
const COMPILED_FROM: &str = "compiled-from";
/// Changes when the same files lead to other compiled rules.
const COMPILER: u32 = 1;

/// The text of a file, if it has arrived.
pub(crate) fn text(storage: &dyn Storage, id: &str) -> Result<Option<String>> {
    let stored = meow_module_lists::content(storage, id)?;
    Ok(stored.and_then(|content| String::from_utf8(content).ok()))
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
