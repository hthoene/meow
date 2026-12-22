//! Lists the content of folders with the names that Chromium knows.

use std::{
    collections::HashMap,
    ffi::{CStr, c_char, c_int},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use libc::{DIR, dirent64};

use super::{Replacement, descriptors::text, paths::as_path, replacements};
use crate::redirect::place::{self, Place};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    c"opendir": opendir,
    c"readdir64": readdir64,
    c"closedir": closedir,
];

type Open = HashMap<usize, Arc<Place>>;

/// Folders of protected profiles that are being listed.
fn open() -> MutexGuard<'static, Option<Open>> {
    static OPEN: Mutex<Option<Open>> = Mutex::new(None);
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn opendir(path: *const c_char) -> *mut DIR {
    // SAFETY: Chromium passes a valid path.
    let target = match place::find(as_path(unsafe { text(path) })) {
        // SAFETY: See above.
        None => return unsafe { libc::opendir(path) },
        Some(Err(cause)) => return super::fail(&cause),
        Some(Ok(target)) => target,
    };
    let Ok(path) = std::ffi::CString::new(target.path.into_os_string().into_encoded_bytes()) else {
        return super::fail_with(libc::ENOENT);
    };
    // SAFETY: The path ends with a zero.
    let folder = unsafe { libc::opendir(path.as_ptr()) };
    if !folder.is_null() {
        let mut open = open();
        open.get_or_insert_default()
            .insert(key_of(folder), Arc::new(target.place));
    }
    folder
}

/// Leaves out what does not belong to the profile.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn readdir64(folder: *mut DIR) -> *mut dirent64 {
    let place = open()
        .as_ref()
        .and_then(|open| open.get(&key_of(folder)).cloned());
    loop {
        // SAFETY: Chromium passes an open folder.
        let entry = unsafe { libc::readdir64(folder) };
        let Some(place) = place.as_ref().filter(|_| !entry.is_null()) else {
            return entry;
        };
        // SAFETY: The entry is valid until the next call for this folder.
        let entry_name = unsafe { &mut (*entry).d_name };
        // SAFETY: Names end with a zero.
        let hidden = unsafe { CStr::from_ptr(entry_name.as_ptr()) };
        if matches!(hidden.to_bytes(), b"." | b"..") {
            return entry;
        }
        let name = hidden.to_str().ok();
        let name = name.and_then(|name| place::show_name(place, name));
        let Some(name) = name.filter(|name| name.len() < entry_name.len()) else {
            continue;
        };
        let letters = name.bytes().chain([0]);
        for (target, letter) in entry_name.iter_mut().zip(letters) {
            *target = letter.cast_signed();
        }
        return entry;
    }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn closedir(folder: *mut DIR) -> c_int {
    if let Some(open) = open().as_mut() {
        open.remove(&key_of(folder));
    }
    // SAFETY: Chromium gives up the folder.
    unsafe { libc::closedir(folder) }
}

/// The C library has a folder at the same place as long as it is open.
fn key_of(folder: *mut DIR) -> usize {
    folder as usize
}
