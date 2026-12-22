//! Finds out whether files are still open.

use std::{
    fs, io,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

use windows_sys::Win32::System::RestartManager::{
    CCH_RM_SESSION_KEY, RmEndSession, RmGetList, RmRegisterResources, RmStartSession,
};

use super::{handles, paths::system_text};
use crate::redirect::shared;

/// Folders with more files are caches. Losing a part of one does no harm.
const MAX_FILES: usize = 100;

/// Whether a process of Meow has a file in this folder of a protected profile open. For others, it is
/// enough to try to move the folder.
pub(in crate::redirect) fn is_used(folder: &Path) -> bool {
    let Some(name) = profile_of(folder).and_then(shared::name) else {
        return false;
    };
    handles::has_profile(&name) || is_used_by_others(folder).unwrap_or(false)
}

/// The files lie in `protected/<name>/data`.
fn profile_of(folder: &Path) -> Option<&str> {
    let secret = shared::secret()?;
    let [_, protected] = secret.folders();
    let inside = super::inside(folder, Path::new(&protected))?;
    inside.components().next()?.as_os_str().to_str()
}

/// The network process opens the cookies and more by itself. Windows can tell who uses a file, for
/// programs that replace it.
#[expect(unsafe_code, reason = "calls Windows")]
fn is_used_by_others(folder: &Path) -> io::Result<bool> {
    let mut files = Vec::new();
    collect(folder, &mut files);
    let texts: Vec<_> = files.iter().map(|file| system_text(file)).collect();
    let texts: Vec<_> = texts.iter().map(Vec::as_ptr).collect();
    let count = u32::try_from(texts.len()).map_err(io::Error::other)?;
    let mut session = 0;
    let mut key = [0; CCH_RM_SESSION_KEY as usize + 1];
    let checked = |code: u32| match code {
        0 => Ok(()),
        code => Err(io::Error::from_raw_os_error(code.cast_signed())),
    };
    // SAFETY: The values are there for the whole calls, and the key has the wanted size.
    unsafe { checked(RmStartSession(&raw mut session, 0, key.as_mut_ptr()))? };
    let (mut needed, mut listed, mut reasons) = (0, 0, 0);
    // SAFETY: See above. All paths end with a zero.
    let registered = unsafe {
        checked(RmRegisterResources(
            session,
            count,
            texts.as_ptr(),
            0,
            null(),
            0,
            null(),
        ))
    };
    // Fails if there are any, because there is no room for the list. Only their number matters.
    // SAFETY: See above.
    unsafe {
        RmGetList(
            session,
            &raw mut needed,
            &raw mut listed,
            null_mut(),
            &raw mut reasons,
        );
        RmEndSession(session);
    }
    registered.map(|()| needed > 0)
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => collect(&entry.path(), files),
            _ => found.push(entry.path()),
        }
    }
    if found.len() <= MAX_FILES {
        files.append(&mut found);
    }
}
