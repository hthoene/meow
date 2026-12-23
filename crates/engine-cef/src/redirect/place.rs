//! Finds out whether a path of Chromium belongs to an open protected profile.

use std::{
    io,
    path::{Component, Path, PathBuf},
    sync::OnceLock,
};

use meow_files::{HiddenFolder, ProfileKey};

use super::{
    shared::{self, Name},
    system::inside,
};

struct Folders {
    /// The folder with all profiles as Chromium knows it.
    visible: PathBuf,
    protected: PathBuf,
}

/// None if this process does not open files of profiles.
fn folders() -> Option<&'static Folders> {
    static FOLDERS: OnceLock<Folders> = OnceLock::new();
    let secret = shared::secret()?;
    Some(FOLDERS.get_or_init(|| {
        let [visible, protected] = secret.folders().map(PathBuf::from);
        Folders { visible, protected }
    }))
}

/// An open protected profile.
pub(super) struct Place {
    pub(super) name: Name,
    pub(super) key: ProfileKey,
    hidden: HiddenFolder,
    folder: String,
}

impl Place {
    fn new(folder: &str) -> Option<Self> {
        let name = shared::name(folder)?;
        Some(Self {
            key: ProfileKey::new(shared::secret()?.key(&name)?),
            hidden: HiddenFolder::of_profile(&folders()?.protected.join(folder)),
            name,
            folder: folder.to_owned(),
        })
    }
}

/// Where something of a protected profile lies.
pub(super) struct Target {
    pub(super) place: Place,
    pub(super) path: PathBuf,
}

/// Returns nothing for everything that is not in an open protected profile. If it is in a locked one,
/// the system fails, because there is a file instead of the folder.
pub(super) fn find(path: &Path) -> Option<io::Result<Target>> {
    shared::active()?;
    let mut parts = inside(path, &folders()?.visible)?.components();
    let Component::Normal(folder) = parts.next()? else {
        return None;
    };
    let place = Place::new(folder.to_str()?)?;
    let path = place.hidden.hide(&place.key, parts.as_path());
    Some(path.map(|path| Target { place, path }))
}

/// The opposite: the path that Chromium knows for one that the system returned.
pub(super) fn show(path: &Path) -> Option<PathBuf> {
    shared::active()?;
    let folders = folders()?;
    let hidden = inside(path, &folders.protected)?;
    let folder = hidden.components().next()?.as_os_str().to_str()?;
    let place = Place::new(folder)?;
    let hidden = inside(path, place.hidden.path())?;
    let visible = place.hidden.show(&place.key, hidden)?;
    Some(folders.visible.join(&place.folder).join(visible))
}

/// Whether a path on the disk belongs to any protected profile.
#[cfg(target_os = "linux")]
pub(super) fn is_protected(path: &Path) -> bool {
    folders().is_some_and(|folders| inside(path, &folders.protected).is_some())
}

/// The name of an entry in a folder of this path on the disk.
pub(super) fn show_name(place: &Place, name: &str) -> Option<String> {
    place.hidden.show_name(&place.key, name)
}
