//! What Chromium learns about a file or folder.

use std::ffi::{c_char, c_int, c_uint};

use libc::{mode_t, stat64};
use meow_files::visible_size;

use super::{Replacement, descriptors::find, paths::system_path, replacements};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    c"__xstat64": stat_of_path,
    c"__lxstat64": stat_of_link,
    c"__fxstat64": stat_of_descriptor,
    c"__fxstatat64": stat_in_folder,
    c"statx": statx,
];

/// Chromium sees the size of the content.
///
/// # Safety
///
/// The status has to be valid.
#[expect(unsafe_code, reason = "changes a status of Chromium")]
unsafe fn show_size(result: c_int, is_encrypted: bool, status: *mut stat64) -> c_int {
    if result == 0 && is_encrypted {
        // SAFETY: The caller vouches for the status, and the system has filled it in.
        let status = unsafe { &mut *status };
        if status.st_mode & libc::S_IFMT == libc::S_IFREG {
            let size = u64::try_from(status.st_size).unwrap_or_default();
            status.st_size = i64::try_from(visible_size(size)).unwrap_or_default();
        }
    }
    result
}

type StatCall = unsafe extern "C" fn(*const c_char, *mut stat64) -> c_int;

/// # Safety
///
/// The path and the status have to be valid.
#[expect(unsafe_code, reason = "calls the C library")]
unsafe fn stat(call: StatCall, path: *const c_char, status: *mut stat64) -> c_int {
    // SAFETY: The caller vouches for the arguments.
    unsafe {
        match system_path(path) {
            Ok(system) => {
                let result = call(system.text.as_ptr(), status);
                show_size(result, system.target.is_some(), status)
            }
            Err(cause) => super::fail(&cause),
        }
    }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn stat_of_path(
    _version: c_int,
    path: *const c_char,
    status: *mut stat64,
) -> c_int {
    // SAFETY: Chromium passes valid arguments.
    unsafe { stat(stat64, path, status) }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn stat_of_link(
    _version: c_int,
    path: *const c_char,
    status: *mut stat64,
) -> c_int {
    // SAFETY: Chromium passes valid arguments.
    unsafe { stat(libc::lstat64, path, status) }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn stat_of_descriptor(
    _version: c_int,
    descriptor: c_int,
    status: *mut stat64,
) -> c_int {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        let result = libc::fstat64(descriptor, status);
        show_size(result, find(descriptor).is_some(), status)
    }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn stat_in_folder(
    _version: c_int,
    folder: c_int,
    path: *const c_char,
    status: *mut stat64,
    flags: c_int,
) -> c_int {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        match system_path(path) {
            Ok(system) => {
                let result = libc::fstatat64(folder, system.text.as_ptr(), status, flags);
                let is_encrypted = system.target.is_some() || find(folder).is_some();
                show_size(result, is_encrypted, status)
            }
            Err(cause) => super::fail(&cause),
        }
    }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn statx(
    folder: c_int,
    path: *const c_char,
    flags: c_int,
    mask: c_uint,
    status: *mut libc::statx,
) -> c_int {
    // SAFETY: Chromium passes a valid path.
    let system = match unsafe { system_path(path) } {
        Ok(system) => system,
        Err(cause) => return super::fail(&cause),
    };
    // SAFETY: Chromium passes valid arguments.
    let result = unsafe { libc::statx(folder, system.text.as_ptr(), flags, mask, status) };
    if result == 0 && (system.target.is_some() || find(folder).is_some()) {
        // SAFETY: The system has filled in the status.
        let status = unsafe { &mut *status };
        if mode_t::from(status.stx_mode) & libc::S_IFMT == libc::S_IFREG {
            status.stx_size = visible_size(status.stx_size);
        }
    }
    result
}
