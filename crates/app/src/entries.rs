//! Installed websites as programs of the system.

use std::{fs, io, path::Path};

use meow_core::{AppEntries, AppEntry, AppId, app_system_name};
use meow_platform::{Entry, EntryIcon};

use crate::default_browser::{installation, stable_program};

/// Those of the system.
#[derive(Debug)]
pub(crate) struct SystemEntries;

impl AppEntries for SystemEntries {
    fn create(&self, entry: &AppEntry) -> io::Result<()> {
        with_entry(entry, meow_platform::create_entry)
    }

    fn restore(&self, entry: &AppEntry) -> io::Result<()> {
        with_entry(entry, meow_platform::restore_entry)
    }

    fn remove(&self, folder: &Path) -> io::Result<()> {
        // The core names it after the app.
        let id = folder.file_name().unwrap_or_default().to_string_lossy();
        let system_name = app_system_name(&AppId(id.into_owned()));
        meow_platform::remove_entry(&system_name, folder)?;
        fs::remove_dir_all(folder)
    }
}

fn with_entry(entry: &AppEntry, act: fn(&Entry<'_>) -> io::Result<()>) -> io::Result<()> {
    let program = stable_program().ok_or(io::ErrorKind::NotFound)?;
    let icons = entry.icons.iter().map(|icon| EntryIcon {
        width_pixels: icon.width_pixels,
        height_pixels: icon.height_pixels,
        png: &icon.png,
    });
    let icons: Vec<_> = icons.collect();
    fs::create_dir_all(&entry.folder)?;
    act(&Entry {
        system_name: &app_system_name(&entry.id),
        title: &entry.title,
        description: &entry.website,
        program: &program,
        arguments: &entry.arguments(),
        icons: &icons,
        folder: &entry.folder,
        installation: &installation_name(&program)?,
    })
}

/// Changes when Meow moves to another place or is installed again.
fn installation_name(program: &Path) -> io::Result<String> {
    let id = installation().map(|installation| installation.id());
    let id = id.transpose().map_err(io::Error::other)?.flatten();
    Ok(format!("{}\n{}", program.display(), id.unwrap_or_default()))
}
