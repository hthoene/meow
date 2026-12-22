//! Where a file is read or written next, and how large it is.

use std::io;

use windows_sys::{
    Win32::{
        Foundation::{ERROR_NEGATIVE_SEEK, HANDLE},
        Storage::FileSystem::{
            self, FILE_BEGIN, FILE_CURRENT, FILE_END, INVALID_FILE_SIZE, INVALID_SET_FILE_POINTER,
        },
    },
    core::BOOL,
};

use super::{
    DONE, FAILED, Replacement, fail,
    handles::{find, resize, size},
    parts,
    raw::FileHandle,
    replacements, set_code, set_error,
};
use crate::redirect::open_files::Seek;

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    "GetFileSize": get_file_size,
    "GetFileSizeEx": get_file_size_ex,
    "SetEndOfFile": set_end_of_file,
    "SetFilePointer": set_file_pointer,
    "SetFilePointerEx": set_file_pointer_ex,
];

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn set_file_pointer_ex(
    handle: HANDLE,
    distance: i64,
    position: *mut i64,
    from: u32,
) -> BOOL {
    let Some(file) = find(handle) else {
        // SAFETY: Chromium passes valid arguments.
        return unsafe { FileSystem::SetFilePointerEx(handle, distance, position, from) };
    };
    let to = match from {
        FILE_BEGIN => Seek::Start(distance),
        FILE_CURRENT => Seek::Current(distance),
        FILE_END => Seek::End(distance),
        _ => return super::unsupported(),
    };
    match file.file.seek(&FileHandle(handle), to) {
        Ok(new) => {
            // SAFETY: Chromium passes a valid place or none.
            if let Some(position) = unsafe { position.as_mut() } {
                *position = i64::try_from(new).unwrap_or(i64::MAX);
            }
            DONE
        }
        Err(cause) if cause.kind() == io::ErrorKind::InvalidInput => {
            set_code(ERROR_NEGATIVE_SEEK);
            FAILED
        }
        Err(cause) => fail(&cause),
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn set_file_pointer(
    handle: HANDLE,
    distance: i32,
    distance_high: *mut i32,
    from: u32,
) -> u32 {
    if find(handle).is_none() {
        let set = FileSystem::SetFilePointer;
        // SAFETY: Chromium passes valid arguments.
        return unsafe { set(handle, distance, distance_high, from) };
    }
    // SAFETY: Chromium passes a valid place or none.
    let high = unsafe { distance_high.as_mut() };
    let distance = high.as_ref().map_or(distance.into(), |high| {
        i64::from(**high) << 32 | i64::from(distance.cast_unsigned())
    });
    let mut position = 0;
    // SAFETY: The place is there for the whole call.
    if unsafe { set_file_pointer_ex(handle, distance, &raw mut position, from) } == FAILED {
        return INVALID_SET_FILE_POINTER;
    }
    let (position_high, low) = parts(position.cast_unsigned());
    if let Some(high) = high {
        *high = position_high.cast_signed();
    }
    // The result can look like a failure.
    set_code(0);
    low
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn set_end_of_file(handle: HANDLE) -> BOOL {
    let Some(file) = find(handle) else {
        // SAFETY: Chromium passes a valid handle.
        return unsafe { FileSystem::SetEndOfFile(handle) };
    };
    let position = *file.file.position();
    resize(handle, &file, position)
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn get_file_size_ex(handle: HANDLE, place: *mut i64) -> BOOL {
    match size(handle) {
        // SAFETY: Chromium passes a valid place.
        None => unsafe { FileSystem::GetFileSizeEx(handle, place) },
        Some(Ok(size)) => {
            // SAFETY: See above.
            unsafe { *place = i64::try_from(size).unwrap_or(i64::MAX) };
            DONE
        }
        Some(Err(cause)) => fail(&cause),
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn get_file_size(handle: HANDLE, high: *mut u32) -> u32 {
    let size = match size(handle) {
        // SAFETY: Chromium passes a valid place or none.
        None => return unsafe { FileSystem::GetFileSize(handle, high) },
        Some(Ok(size)) => size,
        Some(Err(cause)) => {
            set_error(&cause);
            return INVALID_FILE_SIZE;
        }
    };
    let (size_high, low) = parts(size);
    // SAFETY: See above.
    if let Some(high) = unsafe { high.as_mut() } {
        *high = size_high;
    }
    // The result can look like a failure.
    set_code(0);
    low
}
