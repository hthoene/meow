use std::path::PathBuf;

use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    // The local folder, because caches must not follow the user to other computers.
    Some(folder("LOCALAPPDATA")?.join("Meow"))
}
