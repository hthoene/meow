//! Files that Chromium uses as a `FILE` of the C library.

use std::ffi::{c_char, c_int, c_void};

use libc::{FILE, off64_t, size_t, ssize_t};

use super::{
    Replacement,
    descriptors::{close, find, text},
    files::{lseek64, read, write},
    paths::{as_path, open64},
    replacements,
};
use crate::redirect::place;

pub(super) const REPLACEMENTS: &[Replacement] =
    replacements![c"fopen64": fopen64, c"fdopen": fdopen];

/// How a stream uses its file. The C library passes back the value that it got.
#[repr(C)]
struct Functions {
    read: unsafe extern "C" fn(*mut c_void, *mut c_void, size_t) -> ssize_t,
    write: unsafe extern "C" fn(*mut c_void, *const c_void, size_t) -> ssize_t,
    seek: unsafe extern "C" fn(*mut c_void, *mut off64_t, c_int) -> c_int,
    close: unsafe extern "C" fn(*mut c_void) -> c_int,
}

#[expect(unsafe_code, reason = "missing in the crate for the C library")]
unsafe extern "C" {
    fn fopencookie(value: *mut c_void, mode: *const c_char, functions: Functions) -> *mut FILE;
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn fopen64(path: *const c_char, mode: *const c_char) -> *mut FILE {
    // SAFETY: Chromium passes valid texts.
    let (visible, letters) = unsafe { (text(path), text(mode).to_bytes()) };
    if place::find(as_path(visible)).is_none() {
        // SAFETY: See above.
        return unsafe { libc::fopen64(path, mode) };
    }
    let access = match letters.first() {
        Some(b'r') if !letters.contains(&b'+') => libc::O_RDONLY,
        Some(b'r') => libc::O_RDWR,
        Some(b'w') => libc::O_RDWR | libc::O_CREAT | libc::O_TRUNC,
        Some(b'a') => libc::O_RDWR | libc::O_CREAT | libc::O_APPEND,
        _ => return super::fail_with(libc::EINVAL),
    };
    // SAFETY: See above.
    let descriptor = unsafe { open64(path, access | libc::O_CLOEXEC, 0o666) };
    if descriptor < 0 {
        return super::Failure::VALUE;
    }
    stream(descriptor, mode)
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn fdopen(descriptor: c_int, mode: *const c_char) -> *mut FILE {
    if find(descriptor).is_some() {
        return stream(descriptor, mode);
    }
    // SAFETY: Chromium passes valid arguments.
    unsafe { libc::fdopen(descriptor, mode) }
}

#[expect(unsafe_code, reason = "creates a stream with own functions")]
fn stream(descriptor: c_int, mode: *const c_char) -> *mut FILE {
    let functions = Functions {
        read: read_stream,
        write: write_stream,
        seek: seek_stream,
        close: close_stream,
    };
    let Ok(value) = usize::try_from(descriptor) else {
        return super::fail_with(libc::EBADF);
    };
    // SAFETY: The value is no address, only the functions use it. They fit to the crate's types.
    unsafe { fopencookie(value as *mut c_void, mode, functions) }
}

fn descriptor(value: *mut c_void) -> c_int {
    c_int::try_from(value as usize).unwrap_or(-1)
}

#[expect(unsafe_code, reason = "called by the C library")]
unsafe extern "C" fn read_stream(
    value: *mut c_void,
    buffer: *mut c_void,
    count: size_t,
) -> ssize_t {
    // SAFETY: The C library passes a valid buffer.
    unsafe { read(descriptor(value), buffer, count) }
}

/// Unlike elsewhere, 0 says that it failed.
#[expect(unsafe_code, reason = "called by the C library")]
unsafe extern "C" fn write_stream(
    value: *mut c_void,
    bytes: *const c_void,
    count: size_t,
) -> ssize_t {
    // SAFETY: The C library passes valid bytes.
    unsafe { write(descriptor(value), bytes, count) }.max(0)
}

#[expect(unsafe_code, reason = "called by the C library")]
unsafe extern "C" fn seek_stream(value: *mut c_void, offset: *mut off64_t, from: c_int) -> c_int {
    // SAFETY: The C library passes a valid offset.
    let offset = unsafe { &mut *offset };
    let position = lseek64(descriptor(value), *offset, from);
    if position < 0 {
        return -1;
    }
    *offset = position;
    0
}

extern "C" fn close_stream(value: *mut c_void) -> c_int {
    close(descriptor(value))
}
