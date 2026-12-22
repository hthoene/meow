//! Packs an add-on into the file that users install.

use std::{collections::BTreeMap, fs, path::Path};

use meow_addon_file::AddOnFile;

use crate::{
    error::Error,
    files::{read, read_bytes, write},
};

const MANIFEST: &str = "meow-module.json";

/// Joins a component with the manifest and the other files of a folder. Checks it like Meow does.
pub(crate) fn pack(component: &Path, folder: &Path, target: &Path) -> Result<(), Error> {
    let mut files = BTreeMap::new();
    collect(folder, "", &mut files)?;
    files.remove(MANIFEST);
    let manifest = read(&folder.join(MANIFEST))?;
    let file = AddOnFile::pack(read_bytes(component)?, &manifest, &files)?;
    write(target, file.bytes())
}

/// Reads all files by their paths with `/`. Hidden ones belong to other tools and are left out.
fn collect(
    folder: &Path,
    prefix: &str,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), Error> {
    for entry in fs::read_dir(folder).map_err(Error::file(folder))? {
        let entry = entry.map_err(Error::file(folder))?;
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        let kind = entry.file_type().map_err(Error::file(&path))?;
        if kind.is_dir() {
            collect(&path, &format!("{prefix}{name}/"), files)?;
        } else {
            files.insert(format!("{prefix}{name}"), read_bytes(&path)?);
        }
    }
    Ok(())
}
