//! Ways to the system that would get around our functions.

use std::{
    ffi::{CStr, c_char, c_int, c_long, c_void},
    os::fd::RawFd,
};

use super::{
    Replacement,
    descriptors::{close, confirm_close, find, unsupported},
    replacements,
};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    c"syscall": syscall,
    c"dlsym": dlsym,
];

/// Chromium closes descriptors directly after it started a process.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn syscall(
    number: c_long,
    first: usize,
    second: usize,
    third: usize,
    fourth: usize,
    fifth: usize,
    sixth: usize,
) -> c_long {
    if number == libc::SYS_close
        && let Ok(descriptor) = c_int::try_from(first)
    {
        return close(descriptor).into();
    }
    if moved_files(number, [first, second, third]).any(|file| find(file).is_some()) {
        return unsupported();
    }
    // SAFETY: Chromium passes what the call needs. The others are ignored.
    unsafe { libc::syscall(number, first, second, third, fourth, fifth, sixth) }
}

/// The files that a call reads or writes. Chromium has functions of the C library for that, which are
/// replaced.
fn moved_files(number: c_long, arguments: [usize; 3]) -> impl Iterator<Item = RawFd> {
    let [first, second, third] = arguments;
    let files = match number {
        libc::SYS_copy_file_range | libc::SYS_splice => [Some(first), Some(third)],
        libc::SYS_sendfile => [Some(first), Some(second)],
        libc::SYS_fallocate
        | libc::SYS_ftruncate
        | libc::SYS_pread64
        | libc::SYS_preadv
        | libc::SYS_preadv2
        | libc::SYS_pwrite64
        | libc::SYS_pwritev
        | libc::SYS_pwritev2
        | libc::SYS_read
        | libc::SYS_readv
        | libc::SYS_write
        | libc::SYS_writev => [Some(first), None],
        _ => [None, None],
    };
    let files = files.into_iter().flatten();
    files.filter_map(|file| RawFd::try_from(file).ok())
}

/// Chromium has a function `close` of its own, which looks for the one of the C library here. It must
/// not get around the others either.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: Chromium passes valid arguments.
    let found = unsafe { libc::dlsym(library, name) };
    if found.is_null() {
        return found;
    }
    // SAFETY: Names end with a zero.
    let name = unsafe { CStr::from_ptr(name) };
    let replacements = super::all_replacements();
    let Some((_, ours)) = replacements.iter().find(|(known, _)| *known == name) else {
        return found;
    };
    if name == c"close" {
        confirm_close();
    }
    ours.cast_mut()
}
