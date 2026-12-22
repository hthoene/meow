//! Reading and writing through a descriptor.

use std::{
    ffi::{c_int, c_void},
    io, slice,
};

use libc::{iovec, off64_t, size_t, ssize_t};

use super::{
    Replacement, answer,
    descriptors::{Descriptor, find, unsupported},
    replacements,
};
use crate::redirect::open_files::Seek;

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    c"read": read,
    c"pread64": pread64,
    c"write": write,
    c"pwrite64": pwrite64,
    c"writev": writev,
    c"lseek64": lseek64,
    c"ftruncate64": ftruncate64,
    c"fallocate64": fallocate64,
    c"posix_fallocate64": posix_fallocate64,
    c"sendfile64": sendfile64,
];

/// What a successful call returns.
fn length(result: io::Result<usize>) -> ssize_t {
    answer(result.and_then(|length| ssize_t::try_from(length).map_err(io::Error::other)))
}

fn offset(offset: off64_t) -> io::Result<u64> {
    u64::try_from(offset).map_err(|_| io::ErrorKind::InvalidInput.into())
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
pub(super) unsafe extern "C" fn read(
    descriptor: c_int,
    buffer: *mut c_void,
    count: size_t,
) -> ssize_t {
    let Some(file) = find(descriptor) else {
        // SAFETY: Chromium passes a valid buffer.
        return unsafe { libc::read(descriptor, buffer, count) };
    };
    // SAFETY: See above.
    let buffer = unsafe { bytes_mut(buffer, count) };
    length(file.read(&Descriptor(descriptor), buffer))
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn pread64(
    descriptor: c_int,
    buffer: *mut c_void,
    count: size_t,
    from: off64_t,
) -> ssize_t {
    let Some(file) = find(descriptor) else {
        // SAFETY: Chromium passes a valid buffer.
        return unsafe { libc::pread64(descriptor, buffer, count, from) };
    };
    // SAFETY: See above.
    let buffer = unsafe { bytes_mut(buffer, count) };
    let content = file.content();
    length(content.and_then(|file| file.read(&Descriptor(descriptor), buffer, offset(from)?)))
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
pub(super) unsafe extern "C" fn write(
    descriptor: c_int,
    bytes: *const c_void,
    count: size_t,
) -> ssize_t {
    let Some(file) = find(descriptor) else {
        // SAFETY: Chromium passes valid bytes.
        return unsafe { libc::write(descriptor, bytes, count) };
    };
    // SAFETY: See above.
    let bytes = unsafe { bytes_of(bytes, count) };
    length(file.write(&Descriptor(descriptor), bytes).map(|()| count))
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn pwrite64(
    descriptor: c_int,
    bytes: *const c_void,
    count: size_t,
    to: off64_t,
) -> ssize_t {
    let Some(file) = find(descriptor) else {
        // SAFETY: Chromium passes valid bytes.
        return unsafe { libc::pwrite64(descriptor, bytes, count, to) };
    };
    // SAFETY: See above.
    let bytes = unsafe { bytes_of(bytes, count) };
    let content = file.content();
    let written = content.and_then(|file| file.write(&Descriptor(descriptor), bytes, offset(to)?));
    length(written.map(|()| count))
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn writev(descriptor: c_int, parts: *const iovec, count: c_int) -> ssize_t {
    let Some(file) = find(descriptor) else {
        // SAFETY: Chromium passes valid parts.
        return unsafe { libc::writev(descriptor, parts, count) };
    };
    let count = usize::try_from(count).unwrap_or_default();
    // SAFETY: See above.
    let parts = unsafe { slice::from_raw_parts(parts, count) };
    // SAFETY: See above.
    let parts = parts
        .iter()
        .map(|part| unsafe { bytes_of(part.iov_base, part.iov_len) });
    let bytes = parts.collect::<Vec<_>>().concat();
    length(
        file.write(&Descriptor(descriptor), &bytes)
            .map(|()| bytes.len()),
    )
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
pub(super) extern "C" fn lseek64(descriptor: c_int, distance: off64_t, from: c_int) -> off64_t {
    let Some(file) = find(descriptor) else {
        // SAFETY: The call takes no pointers.
        return unsafe { libc::lseek64(descriptor, distance, from) };
    };
    let to = match from {
        libc::SEEK_SET => Seek::Start(distance),
        libc::SEEK_CUR => Seek::Current(distance),
        libc::SEEK_END => Seek::End(distance),
        // Looking for holes in a file.
        _ => return unsupported(),
    };
    let position = file.seek(&Descriptor(descriptor), to);
    answer(position.and_then(|position| position.try_into().map_err(io::Error::other)))
}

#[expect(unsafe_code, reason = "replaces a function of the C library")]
extern "C" fn ftruncate64(descriptor: c_int, size: off64_t) -> c_int {
    let Some(file) = find(descriptor) else {
        // SAFETY: The call takes no pointers.
        return unsafe { libc::ftruncate64(descriptor, size) };
    };
    let content = file.content();
    let resized = content.and_then(|file| file.resize(&Descriptor(descriptor), offset(size)?));
    answer(resized.map(|()| 0))
}

/// Chromium does without it.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
extern "C" fn fallocate64(descriptor: c_int, mode: c_int, from: off64_t, count: off64_t) -> c_int {
    if find(descriptor).is_some() {
        return super::fail_with(libc::EOPNOTSUPP);
    }
    // SAFETY: The call takes no pointers.
    unsafe { libc::fallocate64(descriptor, mode, from, count) }
}

/// Returns an error instead of setting it.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
extern "C" fn posix_fallocate64(descriptor: c_int, from: off64_t, count: off64_t) -> c_int {
    let Some(file) = find(descriptor) else {
        // SAFETY: The call takes no pointers.
        return unsafe { libc::posix_fallocate64(descriptor, from, count) };
    };
    let descriptor = Descriptor(descriptor);
    let grow = || {
        let wanted = offset(from)? + offset(count)?;
        let content = file.content()?;
        if content.size(&descriptor)? < wanted {
            content.resize(&descriptor, wanted)?;
        }
        Ok(())
    };
    let result: io::Result<()> = grow();
    result.map_or_else(|cause| cause.raw_os_error().unwrap_or(libc::EIO), |()| 0)
}

/// Chromium copies the content itself instead.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn sendfile64(
    to: c_int,
    from: c_int,
    offset: *mut off64_t,
    count: size_t,
) -> ssize_t {
    if find(to).is_some() || find(from).is_some() {
        return unsupported();
    }
    // SAFETY: Chromium passes a valid offset or none.
    unsafe { libc::sendfile64(to, from, offset, count) }
}

/// # Safety
///
/// The bytes have to be valid until the end of the call.
#[expect(unsafe_code, reason = "reads bytes of Chromium")]
unsafe fn bytes_of<'a>(bytes: *const c_void, count: usize) -> &'a [u8] {
    if count == 0 {
        return &[];
    }
    // SAFETY: The caller vouches for them.
    unsafe { slice::from_raw_parts(bytes.cast(), count) }
}

/// # Safety
///
/// The buffer has to be valid until the end of the call, and nobody else may use it.
#[expect(unsafe_code, reason = "writes into a buffer of Chromium")]
unsafe fn bytes_mut<'a>(buffer: *mut c_void, count: usize) -> &'a mut [u8] {
    if count == 0 {
        return &mut [];
    }
    // SAFETY: The caller vouches for it.
    unsafe { slice::from_raw_parts_mut(buffer.cast(), count) }
}
