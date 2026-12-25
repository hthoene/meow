//! Windows, Linux and macOS specifics of Meow.

mod clipboard;
mod entries;
mod secret;

use std::{
    fs,
    path::{Path, PathBuf},
};

pub use clipboard::Clipboard;
pub use entries::{Entry, EntryIcon, create_entry, remove_entry, restore_entry};
use meow_ui_protocol::BrowserKind;
pub use secret::{
    OpenedSecret, ProtectedSecret, Protection, SecretError, open_secret, protect_secret,
};

#[cfg_attr(target_os = "windows", path = "windows.rs")]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
mod system;

/// The folder for everything Meow stores about the user. None if the system does not name one.
///
/// The variable `MEOW_DATA` replaces it, for example to try something without the own profile.
pub fn data_folder() -> Option<PathBuf> {
    folder("MEOW_DATA").or_else(system::data_folder)
}

/// Creates a folder and returns its path without links, so that the same file has the same path in every
/// process. Returns the path as it is if the system does not allow that.
pub fn real_folder(folder: PathBuf) -> PathBuf {
    let created = fs::create_dir_all(&folder).and_then(|()| folder.canonicalize());
    created.map_or(folder, system::usual_path)
}

/// The language the user reads, for example `de-DE`.
pub fn language() -> Option<String> {
    sys_locale::get_locale()
}

/// Lets the user choose a folder, beginning with `current`. Returns none if they change their mind.
///
/// Blocks until then.
pub fn choose_folder(current: &Path) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new();
    // It may be gone, and some dialogs do not open then.
    if current.is_dir() {
        dialog = dialog.set_directory(current);
    }
    dialog.pick_folder()
}

/// Lets the user choose a file with this extension, like [`choose_folder`]. `kind` names such files.
pub fn choose_file(kind: &str, extension: &str) -> Option<PathBuf> {
    let dialog = rfd::FileDialog::new();
    dialog.add_filter(kind, &[extension]).pick_file()
}

/// Tells the system that all windows of this process belong to the installed Meow. Has to happen before
/// the first one opens. Returns whether the system agreed.
pub fn identify() -> bool {
    system::identify()
}

/// Lets the system show a window as that of the program with this name, see [`Entry::system_name`].
/// Returns whether the system agreed.
#[cfg(target_os = "windows")]
pub fn identify_window(window: *mut std::ffi::c_void, system_name: &str) -> bool {
    system::identify_window(window, system_name)
}

/// Makes this process return memory it no longer needs to the system. Has to be the first call of the
/// program, before other threads start. Returns whether the system agreed.
pub fn return_unused_memory() -> bool {
    system::return_unused_memory()
}

/// Lets the next program open its window in front of the others, although the user did not start it
/// themselves. Only possible while a window of this process is in front. Returns whether the system
/// agreed.
pub fn give_up_foreground() -> bool {
    system::give_up_foreground()
}

/// Lets the calling thread work only while nothing else needs the processor or the disk. Returns
/// whether the system agreed.
pub fn enter_background() -> bool {
    system::enter_background()
}

/// Opens a file with the program for its type. Returns whether the system found one. Waits for the
/// system, so it needs a thread of its own.
pub fn open_file(file: &Path) -> bool {
    system::open_file(file)
}

/// Shows a file in its folder, like [`open_file`].
pub fn reveal_file(file: &Path) -> bool {
    system::reveal_file(file)
}

/// The name of the program that opens addresses with this scheme. Waits for the system, like
/// [`open_file`].
pub fn program_for(scheme: &str) -> Option<String> {
    system::program_for(scheme)
}

/// Opens an address with the program for its scheme, like [`open_file`].
pub fn open_address(address: &str) -> bool {
    system::open_address(address)
}

/// Whether links from other programs open in Meow. None if the system cannot offer Meow for that. Waits
/// for the system, like [`open_file`].
pub fn is_default_browser() -> Option<bool> {
    system::is_default_browser()
}

/// Lets the user make Meow the browser for links from other programs, like [`open_file`]. `program` starts
/// Meow, and `icon` is a picture for it with 128 pixels. Returns whether the system agreed, although the
/// user may still have to confirm it there.
pub fn choose_default_browser(program: &Path, icon: &[u8]) -> bool {
    system::choose_default_browser(program, icon)
}

/// Where other browsers store the data of this user, whether they are installed or not. The most common
/// ones come first.
pub fn other_browsers() -> Vec<(BrowserKind, PathBuf)> {
    system::other_browsers()
}

/// Tells the system that it should look again which programs there are.
pub fn announce_programs() {
    system::announce_programs();
}

/// The path in an environment variable. Relative ones would depend on where Meow was started.
fn folder(variable: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(variable)?);
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_opens_unknown_addresses() {
        assert_eq!(program_for("meow-unknown-scheme"), None);
    }
}
