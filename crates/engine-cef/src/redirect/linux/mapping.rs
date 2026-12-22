//! Files that Chromium maps into its memory.

use std::{
    ffi::{c_int, c_void},
    io, slice,
};

use libc::{off64_t, size_t};

use super::{
    Replacement, answer,
    descriptors::{Descriptor, find},
    fail_with, replacements,
};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![c"mmap64": mmap64];

/// Chromium gets a decrypted copy. That cannot work if the file changes, or if changes of the memory
/// should reach the file. SQLite reads and writes on its own then.
#[expect(unsafe_code, reason = "replaces a function of the C library")]
unsafe extern "C" fn mmap64(
    address: *mut c_void,
    count: size_t,
    access: c_int,
    flags: c_int,
    descriptor: c_int,
    offset: off64_t,
) -> *mut c_void {
    let file = find(descriptor).filter(|_| flags & libc::MAP_ANONYMOUS == 0);
    let Some(file) = file else {
        // SAFETY: Chromium passes valid arguments.
        return unsafe { libc::mmap64(address, count, access, flags, descriptor, offset) };
    };
    let is_shared = flags & libc::MAP_TYPE != libc::MAP_PRIVATE;
    if file.can_write && is_shared {
        fail_with::<c_int>(libc::ENODEV);
        return libc::MAP_FAILED;
    }
    let flags = flags & !libc::MAP_TYPE | libc::MAP_PRIVATE | libc::MAP_ANONYMOUS;
    let writable = libc::PROT_READ | libc::PROT_WRITE;
    // SAFETY: The arguments are valid, and without a file there is no descriptor.
    let memory = unsafe { libc::mmap64(address, count, writable, flags, -1, 0) };
    if memory == libc::MAP_FAILED {
        return memory;
    }
    // SAFETY: The memory is new and has this size.
    let copy = unsafe { slice::from_raw_parts_mut(memory.cast(), count) };
    let offset = u64::try_from(offset).map_err(io::Error::other);
    let content = file.content();
    let read = content.and_then(|file| file.read(&Descriptor(descriptor), copy, offset?));
    if read.is_err() {
        // SAFETY: Nobody knows the memory yet.
        unsafe { libc::munmap(memory, count) };
        let _failed: c_int = answer(read.map(|_| 0));
        return libc::MAP_FAILED;
    }
    // SAFETY: See above.
    unsafe { libc::mprotect(memory, count, access) };
    memory
}
