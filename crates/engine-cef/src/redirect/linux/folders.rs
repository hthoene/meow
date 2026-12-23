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

/// A folder of a protected profile that is being listed.
struct Listing {
    place: Place,
    /// What Chromium sees until the next call. The C library has only room for the hidden name, which
    /// can be shorter.
    entry: Mutex<Box<dirent64>>,
}

impl Listing {
    #[expect(unsafe_code, reason = "the crate for the C library has no empty entry")]
    fn new(place: Place) -> Self {
        // SAFETY: An entry consists of numbers.
        let entry = unsafe { std::mem::zeroed() };
        Self {
            place,
            entry: Mutex::new(Box::new(entry)),
        }
    }

    /// Returns none if the entry does not belong to the profile.
    fn show(&self, hidden: &Hidden<'_>) -> Option<*mut dirent64> {
        let is_folder_itself = matches!(hidden.name.to_bytes(), b"." | b"..");
        let name = hidden.name.to_str().ok()?;
        let name = if is_folder_itself {
            name.to_owned()
        } else {
            place::show_name(&self.place, name)?
        };
        let mut entry = self.entry.lock().unwrap_or_else(PoisonError::into_inner);
        if name.len() >= entry.d_name.len() {
            return None;
        }
        (entry.d_ino, entry.d_off, entry.d_type) = (hidden.number, hidden.offset, hidden.kind);
        entry.d_reclen = u16::try_from(size_of::<dirent64>()).ok()?;
        let letters = name.bytes().chain([0]);
        for (target, letter) in entry.d_name.iter_mut().zip(letters) {
            *target = letter.cast_signed();
        }
        Some(&raw mut **entry)
    }
}

/// An entry of the C library.
struct Hidden<'a> {
    name: &'a CStr,
    number: u64,
    offset: i64,
    kind: u8,
}

type Open = HashMap<usize, Arc<Listing>>;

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
            .insert(key_of(folder), Arc::new(Listing::new(target.place)));
    }
    folder
}

/// Leaves out what does not belong to the profile.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn readdir64(folder: *mut DIR) -> *mut dirent64 {
    let listing = open()
        .as_ref()
        .and_then(|open| open.get(&key_of(folder)).cloned());
    loop {
        // SAFETY: Chromium passes an open folder.
        let entry = unsafe { libc::readdir64(folder) };
        let Some(listing) = listing.as_ref().filter(|_| !entry.is_null()) else {
            return entry;
        };
        // SAFETY: The entry is valid until the next call for this folder, and its name ends with a
        // zero. It can be shorter than its type says, so there is no reference to all of it.
        let hidden = unsafe {
            Hidden {
                name: CStr::from_ptr((&raw const (*entry).d_name).cast()),
                number: (*entry).d_ino,
                offset: (*entry).d_off,
                kind: (*entry).d_type,
            }
        };
        if let Some(entry) = listing.show(&hidden) {
            return entry;
        }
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
