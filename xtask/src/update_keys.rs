//! The public keys that Meow trusts when it looks for updates.

use std::path::Path;

use crate::{error::Error, files};

/// Returns the keys separated by spaces, or nothing as long as there are none.
pub(crate) fn load(root: &Path) -> Result<Option<String>, Error> {
    let content = files::read(&root.join("packaging/update-keys.txt"))?;
    let lines = content.lines().map(str::trim);
    let keys: Vec<_> = lines
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    Ok((!keys.is_empty()).then(|| keys.join(" ")))
}
