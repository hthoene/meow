use std::path::PathBuf;

use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    Some(folder("HOME")?.join("Library/Application Support/Meow"))
}
