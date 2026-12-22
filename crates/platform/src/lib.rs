//! Windows, Linux and macOS specifics of Meow.

mod clipboard;

use std::path::PathBuf;

pub use clipboard::Clipboard;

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

/// The language the user reads, for example `de-DE`.
pub fn language() -> Option<String> {
    sys_locale::get_locale()
}

/// Tells the system that all windows of this process belong to the installed Meow. Has to happen before
/// the first one opens. Returns whether the system agreed.
pub fn identify() -> bool {
    system::identify()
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

/// The path in an environment variable. Relative ones would depend on where Meow was started.
fn folder(variable: &str) -> Option<PathBuf> {
    let path = PathBuf::from(std::env::var_os(variable)?);
    path.is_absolute().then_some(path)
}
