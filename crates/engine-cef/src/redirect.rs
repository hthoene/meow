//! Leads Chromium's calls for the files of protected profiles to the encrypted ones.
//!
//! Chromium has no place for that, so its calls to the system are replaced: libcef has a table with
//! the addresses of all functions of other libraries, and ours take the place of those for files. They
//! look whether a path belongs to an open protected profile, and otherwise call the system at once.
//! As long as no protected profile was open, that is one look at a number. On Linux, Meow also sees the
//! messages of X11 this way.
//!
//! What a call does that is missing here must never be silent. `profiles/profile-<id>` is a file while
//! the profile is protected, so everything in it seems not to exist, and `cargo xtask smoke` compares
//! the functions that libcef uses with a list of the known ones.

mod open_files;
mod place;
mod shared;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

use std::{borrow::Cow, ffi::OsString, io, path::Path, sync::OnceLock};

use meow_files::ProfileKey;
use tracing::warn;

#[cfg(target_os = "linux")]
use self::linux as system;
#[cfg(target_os = "windows")]
use self::windows as system;

/// What a process does with protected profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Opens their files and tells the others about them.
    Main,
    /// Also opens files by their path.
    OpensFiles,
    /// Uses only files that it gets from another process.
    Receives,
}

/// Tells other processes that protected profiles work in the main one, so they must work there too.
const SWITCH: &str = "protected-profiles";

/// Whether the calls of this process are replaced.
static IS_AVAILABLE: OnceLock<bool> = OnceLock::new();

/// Protected profiles are refused if this is false.
pub(crate) fn is_available() -> bool {
    IS_AVAILABLE.get() == Some(&true)
}

/// Replaces the calls of the main process, before Chromium uses any thread or file. Without that,
/// only protected profiles do not work.
pub(crate) fn prepare_main() {
    let result = system::create_shared().and_then(|()| system::install(Role::Main, ""));
    let _is_first = IS_AVAILABLE.set(result.is_ok()).is_ok();
    FAILURE.set(result.err()).ok();
}

/// Why [`prepare_main`] failed. Nobody writes a log that early.
static FAILURE: OnceLock<Option<io::Error>> = OnceLock::new();

/// Tells where the profiles lie: the folder that Chromium knows, and the one with the protected ones.
pub(crate) fn set_folders(profiles: &Path, protected: &Path) {
    if let Some(Some(cause)) = FAILURE.get() {
        warn!(%cause, "protected profiles do not work");
    }
    let texts = profiles.to_str().zip(protected.to_str());
    if let (Some(secret), Some((profiles, protected))) = (shared::secret(), texts)
        && let Err(cause) = secret.set_folders([profiles, protected])
    {
        warn!(%cause, "protected profiles cannot be used in this folder");
    }
}

/// Replaces the calls of another process, before it handles anything from a website.
pub(crate) fn prepare_other(arguments: &[OsString]) -> io::Result<()> {
    let arguments: Vec<_> = arguments
        .iter()
        .map(|text| text.to_string_lossy())
        .collect();
    let start = format!("--{SWITCH}");
    let mut values = arguments.iter().map(|text| text.strip_prefix(&start));
    let Some(value) = values.find_map(|value| value) else {
        return Ok(());
    };
    system::install(role(&arguments), value.trim_start_matches('='))
}

/// The network process opens the cookies and the cache by itself. On Linux, it comes from a process
/// that only makes copies of itself.
fn role(arguments: &[Cow<'_, str>]) -> Role {
    const OPENS_FILES: [&str; 2] = [
        "--utility-sub-type=network.mojom.NetworkService",
        "--no-zygote-sandbox",
    ];
    let mut arguments = arguments.iter();
    if arguments.any(|argument| OPENS_FILES.contains(&&**argument)) {
        Role::OpensFiles
    } else {
        Role::Receives
    }
}

/// The switch for the other processes and its value, if they have to do something.
pub(crate) fn switch() -> Option<(&'static str, String)> {
    is_available().then(|| (SWITCH, system::switch_value()))
}

/// Lets all processes use the files of a profile. `folder` is the name of its folder.
pub(crate) fn unlock(folder: &str, key: &ProfileKey) -> io::Result<()> {
    let name = shared::name(folder).ok_or(io::ErrorKind::InvalidFilename)?;
    let (Some(public), Some(secret)) = (shared::public(), shared::secret()) else {
        return Err(io::ErrorKind::Unsupported.into());
    };
    if let Err(cause) = system::exclude_from_reports() {
        warn!(%cause, "the system may store parts of the memory after a crash");
    }
    secret.add_profile(&name, key.reveal())?;
    public.activate();
    Ok(())
}

/// Removes what the system has stored about crashes, if that can contain something of the profiles in
/// this folder.
pub(crate) fn remove_reports(protected: &Path) {
    if protected.exists()
        && let Err(cause) = system::remove_reports()
    {
        warn!(kind = ?cause.kind(), "the system may have stored parts of the memory after a crash");
    }
}

/// Overwrites the key of a profile.
pub(crate) fn lock(folder: &str) {
    if let (Some(secret), Some(name)) = (shared::secret(), shared::name(folder)) {
        secret.remove_profile(&name);
    }
}

/// Whether Chromium still has files in the folder of a profile open.
pub(crate) fn is_used(folder: &Path) -> bool {
    system::is_used(folder)
}
