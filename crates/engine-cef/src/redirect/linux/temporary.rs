//! New files and folders whose names Chromium leaves to the C library.

use std::{
    ffi::{c_char, c_int},
    io,
};

use super::{
    Failure, Replacement,
    descriptors::text,
    fail_with,
    paths::{as_path, mkdir, open64},
    replacements,
};
use crate::redirect::place;

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    c"mkstemp64": mkstemp64,
    c"mkostemp64": mkostemp64,
    c"mkdtemp": mkdtemp,
];

/// Tries names for something new until one is free. `path` ends with six letters that change.
///
/// # Safety
///
/// The path has to be valid and writable.
#[expect(unsafe_code, reason = "changes a path of Chromium")]
unsafe fn with_free_name<T: Failure>(
    path: *mut c_char,
    create: impl Fn(*const c_char) -> Option<T>,
) -> T {
    const CHANGING: usize = 6;
    const ATTEMPTS: usize = 100;
    // SAFETY: The caller vouches for the path.
    let length = unsafe { text(path) }.count_bytes();
    let Some(start) = length.checked_sub(CHANGING) else {
        return fail_with(libc::EINVAL);
    };
    for _ in 0..ATTEMPTS {
        let mut random = [0_u8; CHANGING];
        // SAFETY: The buffer has this size.
        unsafe { libc::getrandom(random.as_mut_ptr().cast(), CHANGING, 0) };
        // SAFETY: The path is that long.
        let end = unsafe { std::slice::from_raw_parts_mut(path.add(start).cast(), CHANGING) };
        for (letter, random) in end.iter_mut().zip(random) {
            *letter = b'a' + random % 26;
        }
        if let Some(created) = create(path) {
            return created;
        }
    }
    fail_with(libc::EEXIST)
}

fn name_is_taken() -> bool {
    io::Error::last_os_error().raw_os_error() == Some(libc::EEXIST)
}

/// # Safety
///
/// The path has to be valid.
#[expect(unsafe_code, reason = "reads a path of Chromium")]
unsafe fn is_protected(path: *const c_char) -> bool {
    // SAFETY: The caller vouches for the path.
    place::find(as_path(unsafe { text(path) })).is_some()
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn mkstemp64(path: *mut c_char) -> c_int {
    // SAFETY: Chromium passes a valid path.
    unsafe { mkostemp64(path, 0) }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn mkostemp64(path: *mut c_char, flags: c_int) -> c_int {
    // SAFETY: Chromium passes a valid path that may change.
    unsafe {
        if !is_protected(path) {
            return libc::mkostemp(path, flags);
        }
        let flags = flags | libc::O_RDWR | libc::O_CREAT | libc::O_EXCL;
        with_free_name(path, |path| {
            let descriptor = open64(path, flags, 0o600);
            (descriptor >= 0 || !name_is_taken()).then_some(descriptor)
        })
    }
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn mkdtemp(path: *mut c_char) -> *mut c_char {
    // SAFETY: Chromium passes a valid path that may change.
    unsafe {
        if !is_protected(path) {
            return libc::mkdtemp(path);
        }
        let created = with_free_name(path, |path| {
            let created = mkdir(path, 0o700);
            (created == 0 || !name_is_taken()).then_some(created)
        });
        if created == 0 { path } else { Failure::VALUE }
    }
}
