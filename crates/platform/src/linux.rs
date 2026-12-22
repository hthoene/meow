use std::path::PathBuf;

use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    let data = folder("XDG_DATA_HOME").or_else(|| Some(folder("HOME")?.join(".local/share")))?;
    Some(data.join("meow"))
}
