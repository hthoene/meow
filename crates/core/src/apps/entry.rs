//! What the system shows of installed websites, such as an entry in its start menu.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

use meow_ui_protocol::{AppId, ProfileId};

use tracing::warn;

use crate::launch;

/// An entry that starts an installed website. `Debug` hides which one it is.
pub struct AppEntry {
    pub id: AppId,
    pub profile: ProfileId,
    /// One line without invisible characters that tells whose website it is.
    pub title: String,
    /// The host of the website.
    pub website: String,
    /// The largest one comes first. Empty if the website has none, or if the entry existed before.
    pub icons: Vec<AppIcon>,
    /// Belongs to this entry alone. Whatever is in there disappears together with it.
    pub folder: PathBuf,
}

impl AppEntry {
    /// The arguments that start it. The website has no influence on them.
    pub fn arguments(&self) -> [String; 2] {
        launch::app_arguments(self.profile, &self.id)
    }
}

impl fmt::Debug for AppEntry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AppEntry")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// An icon in one size. The engine has decoded it and encoded it again, so it is no longer what the website
/// sent.
#[derive(Clone, PartialEq, Eq)]
pub struct AppIcon {
    pub width_pixels: u32,
    pub height_pixels: u32,
    pub png: Vec<u8>,
}

impl fmt::Debug for AppIcon {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AppIcon")
            .field("width_pixels", &self.width_pixels)
            .field("height_pixels", &self.height_pixels)
            .finish_non_exhaustive()
    }
}

/// What the engine makes of the icon of a website.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct AppIcons {
    /// For the interface and the window, as a `data:` address.
    pub shown: Option<String>,
    /// See [`AppEntry::icons`].
    pub sizes: Vec<AppIcon>,
}

/// Makes installed websites look like programs. All methods wait for the disk, so they need a thread of
/// their own.
pub trait AppEntries: fmt::Debug + Sync {
    fn create(&self, entry: &AppEntry) -> io::Result<()>;
    /// Creates an entry again that disappeared because Meow was removed and installed again. It stays away if
    /// the user removed it.
    fn restore(&self, entry: &AppEntry) -> io::Result<()>;
    /// `folder` is that of the entry.
    fn remove(&self, folder: &Path) -> io::Result<()>;
}

/// Removes everything that the system shows of a profile. `folder` contains those of its apps.
pub(crate) fn remove_entries(entries: &dyn AppEntries, folder: &Path) {
    let apps = fs::read_dir(folder).into_iter().flatten().flatten();
    for app in apps {
        if let Err(cause) = entries.remove(&app.path()) {
            warn!(kind = ?cause.kind(), "the system shows an app of a deleted profile until the next start");
        }
    }
    // Fails if something is left, and the next start tries again.
    let _ = fs::remove_dir(folder);
}

/// The name under which the system keeps the windows and the entry of an app together.
pub fn app_system_name(id: &AppId) -> String {
    format!("meow-app-{}", id.0)
}

#[cfg(test)]
/// Leaves a file instead of an entry, so that tests see what the system would show.
#[derive(Debug)]
pub(crate) struct TestEntries;

#[cfg(test)]
impl AppEntries for TestEntries {
    fn create(&self, entry: &AppEntry) -> io::Result<()> {
        fs::create_dir_all(&entry.folder)?;
        fs::write(entry.folder.join("title"), &entry.title)
    }
    fn restore(&self, entry: &AppEntry) -> io::Result<()> {
        self.create(entry)
    }
    fn remove(&self, folder: &Path) -> io::Result<()> {
        fs::remove_dir_all(folder)
    }
}
