//! Locks on parts of a file.
//!
//! Windows does not let others read or write a locked part. Encrypted files have their content at
//! other places, so a lock would hit the wrong one. All locks lie far behind the end instead, where
//! they only stop each other.

use windows_sys::{
    Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{self, LOCK_FILE_FLAGS},
        System::IO::OVERLAPPED,
    },
    core::BOOL,
};

use super::{Replacement, handles::find, replacements};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    "LockFile": lock_file,
    "LockFileEx": lock_file_ex,
    "UnlockFile": unlock_file,
    "UnlockFileEx": unlock_file_ex,
];

/// In the high part of an offset. No file is that large.
const FAR: u32 = 0x4000_0000;
/// `LevelDB` locks everything, which would reach beyond the last possible offset.
const LONGEST: u32 = FAR - 1;

/// The high parts of the offset and the length for Windows.
fn moved(handle: HANDLE, offset: u32, length: u32) -> (u32, u32) {
    if find(handle).is_some() {
        (offset | FAR, length.min(LONGEST))
    } else {
        (offset, length)
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn lock_file(
    handle: HANDLE,
    offset: u32,
    offset_high: u32,
    length: u32,
    length_high: u32,
) -> BOOL {
    let (offset_high, length_high) = moved(handle, offset_high, length_high);
    // SAFETY: Chromium passes valid arguments.
    unsafe { FileSystem::LockFile(handle, offset, offset_high, length, length_high) }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn unlock_file(
    handle: HANDLE,
    offset: u32,
    offset_high: u32,
    length: u32,
    length_high: u32,
) -> BOOL {
    let (offset_high, length_high) = moved(handle, offset_high, length_high);
    // SAFETY: Chromium passes valid arguments.
    unsafe { FileSystem::UnlockFile(handle, offset, offset_high, length, length_high) }
}

/// Runs `call` with another offset in the structure, which Chromium gets back unchanged.
///
/// # Safety
///
/// The structure has to be valid.
#[expect(unsafe_code, reason = "changes a structure of Chromium")]
unsafe fn with_moved(
    handle: HANDLE,
    length_high: u32,
    overlapped: *mut OVERLAPPED,
    call: impl FnOnce(u32) -> BOOL,
) -> BOOL {
    // SAFETY: Files use this part of the structure, and the caller vouches for it.
    let before = unsafe { (*overlapped).Anonymous.Anonymous.OffsetHigh };
    let (offset, length) = moved(handle, before, length_high);
    // SAFETY: See above.
    unsafe { (*overlapped).Anonymous.Anonymous.OffsetHigh = offset };
    let result = call(length);
    // SAFETY: See above.
    unsafe { (*overlapped).Anonymous.Anonymous.OffsetHigh = before };
    result
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn lock_file_ex(
    handle: HANDLE,
    flags: LOCK_FILE_FLAGS,
    reserved: u32,
    length: u32,
    length_high: u32,
    overlapped: *mut OVERLAPPED,
) -> BOOL {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        with_moved(handle, length_high, overlapped, |length_high| {
            FileSystem::LockFileEx(handle, flags, reserved, length, length_high, overlapped)
        })
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn unlock_file_ex(
    handle: HANDLE,
    reserved: u32,
    length: u32,
    length_high: u32,
    overlapped: *mut OVERLAPPED,
) -> BOOL {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        with_moved(handle, length_high, overlapped, |length_high| {
            FileSystem::UnlockFileEx(handle, reserved, length, length_high, overlapped)
        })
    }
}
