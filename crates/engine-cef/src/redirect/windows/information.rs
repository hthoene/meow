//! What Chromium learns about a file or folder, and what it changes besides the content.

use std::{ffi::c_void, io, slice};

use windows_sys::{
    Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            self, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, FILE_END_OF_FILE_INFO,
            FILE_INFO_BY_HANDLE_CLASS, FILE_RENAME_INFO, FILE_STANDARD_INFO, FileAllocationInfo,
            FileAttributeTagInfo, FileBasicInfo, FileDispositionInfo, FileDispositionInfoEx,
            FileEndOfFileInfo, FileIdInfo, FileIoPriorityHintInfo, FileRenameInfo,
            FileRenameInfoEx, FileStandardInfo, GET_FILEEX_INFO_LEVELS, WIN32_FILE_ATTRIBUTE_DATA,
        },
    },
    core::{BOOL, PCWSTR},
};

use super::{
    DONE, FAILED, Replacement, fail,
    handles::{find, resize},
    joined, parts,
    paths::system_path,
    replacements, unsupported,
};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    "GetFileAttributesExW": get_file_attributes_ex,
    "GetFileInformationByHandle": get_file_information_by_handle,
    "GetFileInformationByHandleEx": get_file_information_by_handle_ex,
    "SetFileInformationByHandle": set_file_information_by_handle,
];

/// Chromium sees the size of the content.
pub(super) fn show_size(attributes: u32, high: &mut u32, low: &mut u32) {
    if attributes & FILE_ATTRIBUTE_DIRECTORY == 0 {
        (*high, *low) = parts(meow_files::visible_size(joined(*high, *low)));
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn get_file_attributes_ex(
    path: PCWSTR,
    level: GET_FILEEX_INFO_LEVELS,
    data: *mut c_void,
) -> BOOL {
    // SAFETY: Chromium passes valid arguments. There is only one level.
    unsafe {
        let system = match system_path(path) {
            Ok(system) => system,
            Err(cause) => return fail(&cause),
        };
        let result = FileSystem::GetFileAttributesExW(system.as_ptr(), level, data);
        if result != FAILED && system.target.is_some() {
            let data = &mut *data.cast::<WIN32_FILE_ATTRIBUTE_DATA>();
            let (high, low) = (&mut data.nFileSizeHigh, &mut data.nFileSizeLow);
            show_size(data.dwFileAttributes, high, low);
        }
        result
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn get_file_information_by_handle(
    handle: HANDLE,
    data: *mut BY_HANDLE_FILE_INFORMATION,
) -> BOOL {
    // SAFETY: Chromium passes a valid place.
    unsafe {
        let result = FileSystem::GetFileInformationByHandle(handle, data);
        if result != FAILED && find(handle).is_some() {
            let data = &mut *data;
            let (high, low) = (&mut data.nFileSizeHigh, &mut data.nFileSizeLow);
            show_size(data.dwFileAttributes, high, low);
        }
        result
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn get_file_information_by_handle_ex(
    handle: HANDLE,
    class: FILE_INFO_BY_HANDLE_CLASS,
    data: *mut c_void,
    bytes: u32,
) -> BOOL {
    let is_ours = find(handle).is_some();
    let is_known = [
        FileBasicInfo,
        FileStandardInfo,
        FileAttributeTagInfo,
        FileIdInfo,
    ];
    if is_ours && !is_known.contains(&class) {
        return unsupported();
    }
    // SAFETY: Chromium passes a valid place.
    unsafe {
        let result = FileSystem::GetFileInformationByHandleEx(handle, class, data, bytes);
        if result != FAILED && is_ours && class == FileStandardInfo {
            let data = &mut *data.cast::<FILE_STANDARD_INFO>();
            let size = meow_files::visible_size(data.EndOfFile.cast_unsigned());
            data.EndOfFile = size.cast_signed();
        }
        result
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
#[expect(non_upper_case_globals, reason = "the names of the crate for Windows")]
unsafe extern "system" fn set_file_information_by_handle(
    handle: HANDLE,
    class: FILE_INFO_BY_HANDLE_CLASS,
    data: *const c_void,
    bytes: u32,
) -> BOOL {
    let set = FileSystem::SetFileInformationByHandle;
    let Some(file) = find(handle) else {
        // SAFETY: Chromium passes valid arguments.
        return unsafe { set(handle, class, data, bytes) };
    };
    match class {
        FileEndOfFileInfo => {
            // SAFETY: This class has this structure.
            let end = unsafe { &*data.cast::<FILE_END_OF_FILE_INFO>() };
            resize(handle, &file, end.EndOfFile.cast_unsigned())
        }
        // Only asks for room on the disk.
        FileAllocationInfo => DONE,
        // SAFETY: This class has this structure.
        FileRenameInfo | FileRenameInfoEx => unsafe { rename(handle, class, data.cast()) },
        FileBasicInfo | FileDispositionInfo | FileDispositionInfoEx | FileIoPriorityHintInfo => {
            // SAFETY: Chromium passes valid arguments.
            unsafe { set(handle, class, data, bytes) }
        }
        _ => unsupported(),
    }
}

/// # Safety
///
/// The structure has to be valid, with the new path behind it.
#[expect(unsafe_code, reason = "reads and writes structures of Windows")]
unsafe fn rename(
    handle: HANDLE,
    class: FILE_INFO_BY_HANDLE_CLASS,
    data: *const FILE_RENAME_INFO,
) -> BOOL {
    // SAFETY: The caller vouches for the structure.
    let path = unsafe {
        let letters = (*data).FileNameLength / 2;
        let letters = usize::try_from(letters).unwrap_or_default();
        let mut path =
            slice::from_raw_parts((&raw const (*data).FileName).cast(), letters).to_vec();
        path.push(0);
        path
    };
    // SAFETY: The path ends with a zero.
    let target = match unsafe { system_path(path.as_ptr()) } {
        Ok(target) if target.target.is_some() => target,
        Ok(_) => {
            return super::leaves_profile();
        }
        Err(cause) => return fail(&cause),
    };
    let path = target.text();
    let bytes = size_of::<FILE_RENAME_INFO>() + size_of_val(path);
    // Numbers of this size, so that the structure starts at a valid address.
    let mut buffer = vec![0_u64; bytes.div_ceil(size_of::<u64>())];
    let new = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    let name_bytes = size_of_val(path).saturating_sub(size_of::<u16>());
    let sizes = (u32::try_from(name_bytes), u32::try_from(bytes));
    let (Ok(name_bytes), Ok(bytes)) = sizes else {
        return fail(&io::ErrorKind::InvalidFilename.into());
    };
    // SAFETY: The buffer has room for the structure and the path behind it.
    unsafe {
        new.write(data.read());
        (*new).FileNameLength = name_bytes;
        let name = (&raw mut (*new).FileName).cast::<u16>();
        name.copy_from_nonoverlapping(path.as_ptr(), path.len());
        FileSystem::SetFileInformationByHandle(handle, class, new.cast(), bytes)
    }
}
