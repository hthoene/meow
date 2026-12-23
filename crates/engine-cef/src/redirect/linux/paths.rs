//! Calls that get the path of a file or folder.

use std::{
    borrow::Cow,
    ffi::{CStr, CString, OsStr, c_char, c_int},
    io,
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

use libc::{mode_t, size_t, ssize_t, timespec, timeval};

use super::{
    Replacement,
    descriptors::{adopt, flags_for_system, text, unsupported},
    fail_with, replacements,
};
use crate::redirect::{
    place::{self, Target},
    shared,
};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    c"open64": open64,
    c"openat64": openat64,
    c"creat64": creat64,
    c"access": access,
    c"chmod": chmod,
    c"unlink": unlink,
    c"unlinkat": unlinkat,
    c"remove": remove,
    c"rmdir": rmdir,
    c"mkdir": mkdir,
    c"rename": rename,
    c"link": link,
    c"symlink": symlink,
    c"readlink": readlink,
    c"realpath": realpath,
    c"utimes": utimes,
    c"utimensat": utimensat,
    c"inotify_add_watch": inotify_add_watch,
    c"statfs64": statfs64,
    c"statvfs64": statvfs64,
];

pub(super) fn as_path(text: &CStr) -> &Path {
    Path::new(OsStr::from_bytes(text.to_bytes()))
}

/// The part of a path below a folder.
pub(in crate::redirect) fn inside<'a>(path: &'a Path, folder: &Path) -> Option<&'a Path> {
    path.strip_prefix(folder).ok()
}

fn as_text(path: PathBuf) -> io::Result<CString> {
    let text = CString::new(path.into_os_string().into_vec());
    text.map_err(|_| io::ErrorKind::InvalidFilename.into())
}

/// The path that the system needs for one of Chromium.
pub(super) struct SystemPath<'a> {
    pub(super) text: Cow<'a, CStr>,
    /// None for everything outside of open protected profiles.
    pub(super) target: Option<Target>,
}

/// # Safety
///
/// The path has to be valid until the end of the call, and end with a zero.
#[expect(unsafe_code, reason = "reads a path of Chromium")]
pub(super) unsafe fn system_path<'a>(path: *const c_char) -> io::Result<SystemPath<'a>> {
    // SAFETY: The caller vouches for the path.
    let visible = unsafe { text(path) };
    let Some(target) = place::find(as_path(visible)).transpose()? else {
        return Ok(SystemPath {
            text: visible.into(),
            target: None,
        });
    };
    Ok(SystemPath {
        text: as_text(target.path.clone())?.into(),
        target: Some(target),
    })
}

/// Defines functions that do the same with another path.
macro_rules! with_path {
    ($($visible:vis fn $name:ident($path:ident: *const c_char $(, $argument:ident: $type:ty)*)
        -> $result:ty { $call:expr })*) => {$(
        #[expect(unsafe_code, reason = "replaces a function of the C library")]
        $visible unsafe extern "C" fn $name(
            $path: *const c_char $(, $argument: $type)*
        ) -> $result {
            // SAFETY: Chromium passes a valid path.
            let system = match unsafe { system_path($path) } {
                Ok(system) => system,
                Err(cause) => return super::fail(&cause),
            };
            // An empty path stands for none.
            let $path = if $path.is_null() { $path } else { system.text.as_ptr() };
            // SAFETY: Chromium passes valid arguments, and the new path is valid as well.
            unsafe { $call }
        }
    )*};
}

with_path! {
    fn access(path: *const c_char, mode: c_int) -> c_int { libc::access(path, mode) }
    fn chmod(path: *const c_char, mode: mode_t) -> c_int { libc::chmod(path, mode) }
    fn unlink(path: *const c_char) -> c_int { libc::unlink(path) }
    fn remove(path: *const c_char) -> c_int { libc::remove(path) }
    fn rmdir(path: *const c_char) -> c_int { libc::rmdir(path) }
    pub(super) fn mkdir(path: *const c_char, mode: mode_t) -> c_int { libc::mkdir(path, mode) }
    fn utimes(path: *const c_char, times: *const timeval) -> c_int { libc::utimes(path, times) }
    fn statfs64(path: *const c_char, status: *mut libc::statfs64) -> c_int {
        libc::statfs64(path, status)
    }
    fn statvfs64(path: *const c_char, status: *mut libc::statvfs64) -> c_int {
        libc::statvfs64(path, status)
    }
    fn readlink(path: *const c_char, buffer: *mut c_char, count: size_t) -> ssize_t {
        libc::readlink(path, buffer, count)
    }
}

/// Defines functions that do the same with another path, which is not their first argument.
macro_rules! with_later_path {
    ($(fn $name:ident($first:ident: $first_type:ty, $path:ident: *const c_char
        $(, $argument:ident: $type:ty)*) { $call:expr })*) => {$(
        #[expect(unsafe_code, reason = "replaces a function of the C library")]
        unsafe extern "C" fn $name(
            $first: $first_type,
            $path: *const c_char
            $(, $argument: $type)*
        ) -> c_int {
            // SAFETY: Chromium passes a valid path.
            let system = match unsafe { system_path($path) } {
                Ok(system) => system,
                Err(cause) => return super::fail(&cause),
            };
            // An empty path stands for none.
            let $path = if $path.is_null() { $path } else { system.text.as_ptr() };
            // SAFETY: Chromium passes valid arguments, and the new path is valid as well.
            unsafe { $call }
        }
    )*};
}

with_later_path! {
    fn unlinkat(folder: c_int, path: *const c_char, flags: c_int) {
        libc::unlinkat(folder, path, flags)
    }
    fn utimensat(folder: c_int, path: *const c_char, times: *const timespec, flags: c_int) {
        libc::utimensat(folder, path, times, flags)
    }
    fn inotify_add_watch(watcher: c_int, path: *const c_char, events: u32) {
        libc::inotify_add_watch(watcher, path, events)
    }
    fn symlink(content: *const c_char, path: *const c_char) { libc::symlink(content, path) }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
pub(super) unsafe extern "C" fn open64(path: *const c_char, flags: c_int, mode: mode_t) -> c_int {
    // SAFETY: Chromium passes valid arguments.
    unsafe { openat64(libc::AT_FDCWD, path, flags, mode) }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn creat64(path: *const c_char, mode: mode_t) -> c_int {
    let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC;
    // SAFETY: Chromium passes valid arguments.
    unsafe { open64(path, flags, mode) }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn openat64(
    folder: c_int,
    path: *const c_char,
    flags: c_int,
    mode: mode_t,
) -> c_int {
    // SAFETY: Chromium passes a valid path.
    let system = match unsafe { system_path(path) } {
        Ok(system) => system,
        Err(cause) => return super::fail(&cause),
    };
    if system.target.is_none()
        && flags & libc::O_CREAT != 0
        && is_below_protected(folder, as_path(&system.text))
    {
        return unsupported();
    }
    let system_flags = match &system.target {
        Some(_) => flags_for_system(flags),
        None => flags,
    };
    // SAFETY: The path is valid, and `mode` is ignored unless the flags need it.
    let descriptor = unsafe { libc::openat64(folder, system.text.as_ptr(), system_flags, mode) };
    match &system.target {
        Some(target) if descriptor >= 0 => adopt(descriptor, flags, target),
        _ => descriptor,
    }
}

/// Whether a path starts at an open folder with encrypted files. Chromium does not use such paths, and
/// the new file would be readable.
fn is_below_protected(folder: c_int, path: &Path) -> bool {
    if folder == libc::AT_FDCWD || path.is_absolute() || shared::active().is_none() {
        return false;
    }
    let folder = std::fs::read_link(format!("/proc/self/fd/{folder}"));
    folder.is_ok_and(|folder| place::is_protected(&folder))
}

type PairCall = unsafe extern "C" fn(*const c_char, *const c_char) -> c_int;

/// Calls a function that moves or links a file. Chromium copies the content itself if one of the paths
/// is not in the same protected profile, because this fails like between two disks then.
///
/// # Safety
///
/// Both paths have to be valid.
#[expect(unsafe_code, reason = "calls the C library")]
unsafe fn with_both(call: PairCall, from: *const c_char, to: *const c_char) -> c_int {
    // SAFETY: The caller vouches for the paths.
    let (from, to) = match unsafe { (system_path(from), system_path(to)) } {
        (Ok(from), Ok(to)) => (from, to),
        (Err(cause), _) | (_, Err(cause)) => return super::fail(&cause),
    };
    let profile = |path: &SystemPath<'_>| path.target.as_ref().map(|target| target.place.name);
    if profile(&from) != profile(&to) && as_path(&from.text).symlink_metadata().is_ok() {
        return fail_with(libc::EXDEV);
    }
    // SAFETY: Both paths are valid.
    unsafe { call(from.text.as_ptr(), to.text.as_ptr()) }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn rename(from: *const c_char, to: *const c_char) -> c_int {
    // SAFETY: Chromium passes valid paths.
    unsafe { with_both(libc::rename, from, to) }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn link(from: *const c_char, to: *const c_char) -> c_int {
    // SAFETY: Chromium passes valid paths.
    unsafe { with_both(libc::link, from, to) }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn realpath(path: *const c_char, buffer: *mut c_char) -> *mut c_char {
    // SAFETY: Chromium passes a valid path.
    let system = match unsafe { system_path(path) } {
        Ok(system) => system,
        Err(cause) => return super::fail(&cause),
    };
    if system.target.is_none() {
        // SAFETY: Chromium passes room for a path or nothing.
        return unsafe { libc::realpath(path, buffer) };
    }
    let real = std::fs::canonicalize(as_path(&system.text));
    let shown = real.and_then(|real| as_text(place::show(&real).unwrap_or(real)));
    let shown = match shown {
        Ok(shown) => shown,
        Err(cause) => return super::fail(&cause),
    };
    let bytes = shown.as_bytes_with_nul();
    if bytes.len() > usize::try_from(libc::PATH_MAX).unwrap_or_default() {
        return fail_with(libc::ENAMETOOLONG);
    }
    let buffer = if buffer.is_null() {
        // SAFETY: Whoever passes no buffer frees the result.
        unsafe { libc::malloc(bytes.len()).cast::<c_char>() }
    } else {
        buffer
    };
    if !buffer.is_null() {
        // SAFETY: There is room for the longest path, or exactly this one.
        unsafe {
            bytes
                .as_ptr()
                .cast::<c_char>()
                .copy_to_nonoverlapping(buffer, bytes.len());
        };
    }
    buffer
}
