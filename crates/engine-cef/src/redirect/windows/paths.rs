//! Calls that get the path of a file or folder.

use std::{
    ffi::OsString,
    io, iter,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Component, Path, PathBuf, Prefix},
    slice,
};

use windows_sys::{
    Win32::{
        Foundation::HANDLE,
        Security::SECURITY_ATTRIBUTES,
        Storage::FileSystem::{self, INVALID_FILE_ATTRIBUTES},
    },
    core::{BOOL, PCWSTR, PWSTR},
};

use super::{FAILED, Replacement, replacements, set_error};
use crate::redirect::place::{self, Target};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    "CreateDirectoryW": create_directory,
    "DeleteFileW": delete_file,
    "GetDiskFreeSpaceExW": get_disk_free_space_ex,
    "GetDiskFreeSpaceW": get_disk_free_space,
    "GetFileAttributesW": get_file_attributes,
    "GetFinalPathNameByHandleW": get_final_path_name_by_handle,
    "GetLongPathNameW": get_long_path_name,
    "GetShortPathNameW": get_short_path_name,
    "RemoveDirectoryW": remove_directory,
    "SetFileAttributesW": set_file_attributes,
];

/// Lets Windows take a path as it is, which can be longer then.
const AS_IT_IS: &str = r"\\?\";
const LONGEST_PATH: usize = 32_768;

/// # Safety
///
/// The text has to be valid and end with a zero, or be null.
#[expect(unsafe_code, reason = "reads a text of Chromium")]
unsafe fn letters<'a>(text: PCWSTR) -> &'a [u16] {
    if text.is_null() {
        return &[];
    }
    // SAFETY: The caller vouches for the text.
    unsafe {
        let mut length = 0;
        while text.add(length).read() != 0 {
            length += 1;
        }
        slice::from_raw_parts(text, length)
    }
}

/// The path that Chromium passed. Empty if there is none.
///
/// # Safety
///
/// Like [`letters`].
#[expect(unsafe_code, reason = "reads a text of Chromium")]
pub(super) unsafe fn as_path(text: PCWSTR) -> PathBuf {
    // SAFETY: The caller vouches for the text.
    OsString::from_wide(unsafe { letters(text) }).into()
}

/// The path for Windows, with a zero at the end. Hidden names are longer than visible ones.
pub(super) fn system_text(path: &Path) -> Vec<u16> {
    let mut components = path.components();
    let start = match components.next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(_) => AS_IT_IS,
            _ => "",
        },
        _ => "",
    };
    let text = start.encode_utf16().chain(path.as_os_str().encode_wide());
    text.chain(iter::once(0)).collect()
}

/// The part of a path below a folder. Windows ignores case, and a path can start in several ways.
pub(in crate::redirect) fn inside<'a>(path: &'a Path, folder: &Path) -> Option<&'a Path> {
    let mut parts = path.components();
    for wanted in folder.components() {
        let is_same = match (parts.next()?, wanted) {
            (Component::Prefix(part), Component::Prefix(wanted)) => {
                is_same_start(part.kind(), wanted.kind())
            }
            (Component::Normal(part), Component::Normal(wanted)) => {
                part.eq_ignore_ascii_case(wanted)
            }
            (part, wanted) => part == wanted,
        };
        if !is_same {
            return None;
        }
    }
    Some(parts.as_path())
}

fn is_same_start(one: Prefix<'_>, other: Prefix<'_>) -> bool {
    use Prefix::{Disk, UNC, VerbatimDisk, VerbatimUNC};
    match (one, other) {
        (Disk(one) | VerbatimDisk(one), Disk(other) | VerbatimDisk(other)) => {
            one.eq_ignore_ascii_case(&other)
        }
        (
            UNC(server, folder) | VerbatimUNC(server, folder),
            UNC(other_server, other_folder) | VerbatimUNC(other_server, other_folder),
        ) => server.eq_ignore_ascii_case(other_server) && folder.eq_ignore_ascii_case(other_folder),
        (one, other) => one == other,
    }
}

/// The path that Windows needs for one of Chromium.
pub(super) struct SystemPath {
    original: PCWSTR,
    text: Vec<u16>,
    /// None for everything outside of open protected profiles.
    pub(super) target: Option<Target>,
}

impl SystemPath {
    pub(super) fn as_ptr(&self) -> PCWSTR {
        if self.target.is_some() {
            self.text.as_ptr()
        } else {
            self.original
        }
    }

    /// The path in a protected profile, with a zero at the end.
    pub(super) fn text(&self) -> &[u16] {
        &self.text
    }
}

/// # Safety
///
/// Like [`letters`], until the end of the call.
#[expect(unsafe_code, reason = "reads a path of Chromium")]
pub(super) unsafe fn system_path(original: PCWSTR) -> io::Result<SystemPath> {
    // SAFETY: The caller vouches for the path.
    let target = place::find(&unsafe { as_path(original) }).transpose()?;
    let text = target.as_ref().map(|target| system_text(&target.path));
    Ok(SystemPath {
        original,
        text: text.unwrap_or_default(),
        target,
    })
}

/// Defines functions that do the same with another path.
macro_rules! with_path {
    ($($visible:vis fn $name:ident($path:ident: PCWSTR $(, $argument:ident: $type:ty)*)
        -> $result:ty, or $failed:expr, { $call:expr })*) => {$(
        #[expect(unsafe_code, reason = "replaces a function of Windows")]
        $visible unsafe extern "system" fn $name($path: PCWSTR $(, $argument: $type)*) -> $result {
            // SAFETY: Chromium passes a valid path.
            let system = match unsafe { system_path($path) } {
                Ok(system) => system,
                Err(cause) => {
                    set_error(&cause);
                    return $failed;
                }
            };
            let $path = system.as_ptr();
            // SAFETY: Chromium passes valid arguments, and the new path is valid as well.
            unsafe { $call }
        }
    )*};
}

with_path! {
    fn create_directory(path: PCWSTR, security: *const SECURITY_ATTRIBUTES) -> BOOL, or FAILED, {
        FileSystem::CreateDirectoryW(path, security)
    }
    pub(super) fn delete_file(path: PCWSTR) -> BOOL, or FAILED, { FileSystem::DeleteFileW(path) }
    fn get_disk_free_space_ex(
        path: PCWSTR, available: *mut u64, all: *mut u64, free: *mut u64
    ) -> BOOL, or FAILED, {
        FileSystem::GetDiskFreeSpaceExW(path, available, all, free)
    }
    fn get_disk_free_space(
        path: PCWSTR, sectors: *mut u32, bytes: *mut u32, free: *mut u32, all: *mut u32
    ) -> BOOL, or FAILED, {
        FileSystem::GetDiskFreeSpaceW(path, sectors, bytes, free, all)
    }
    pub(super) fn get_file_attributes(path: PCWSTR) -> u32, or INVALID_FILE_ATTRIBUTES, {
        FileSystem::GetFileAttributesW(path)
    }
    fn remove_directory(path: PCWSTR) -> BOOL, or FAILED, { FileSystem::RemoveDirectoryW(path) }
    fn set_file_attributes(path: PCWSTR, attributes: u32) -> BOOL, or FAILED, {
        FileSystem::SetFileAttributesW(path, attributes)
    }
}

/// Writes a path like Windows does: returns its length, or the size that the buffer has to have.
///
/// # Safety
///
/// The buffer has to have this size.
#[expect(unsafe_code, reason = "writes into a buffer of Chromium")]
unsafe fn give(path: &[u16], buffer: PWSTR, size: u32) -> u32 {
    let length = u32::try_from(path.len()).unwrap_or(u32::MAX - 1);
    if length >= size {
        return length + 1;
    }
    // SAFETY: There is room for the path and a zero.
    unsafe {
        buffer.copy_from_nonoverlapping(path.as_ptr(), path.len());
        buffer.add(path.len()).write(0);
    }
    length
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn get_final_path_name_by_handle(
    handle: HANDLE,
    buffer: PWSTR,
    size: u32,
    flags: u32,
) -> u32 {
    let get = FileSystem::GetFinalPathNameByHandleW;
    if crate::redirect::shared::active().is_none() {
        // SAFETY: Chromium passes valid arguments.
        return unsafe { get(handle, buffer, size, flags) };
    }
    let mut path = vec![0; LONGEST_PATH];
    let room = u32::try_from(path.len()).unwrap_or_default();
    // SAFETY: The buffer has this size.
    let length = unsafe { get(handle, path.as_mut_ptr(), room, flags) };
    if length == 0 || length > room {
        return 0;
    }
    path.truncate(usize::try_from(length).unwrap_or_default());
    let shown = place::show(&PathBuf::from(OsString::from_wide(&path)));
    let path = shown.map_or(path, |shown| {
        let mut shown = system_text(&shown);
        shown.pop();
        shown
    });
    // SAFETY: Chromium passes a buffer of this size.
    unsafe { give(&path, buffer, size) }
}

/// Encrypted files have no second name.
///
/// # Safety
///
/// The path has to be valid, and the buffer has to have this size.
#[expect(unsafe_code, reason = "reads a path of Chromium")]
unsafe fn same_name(path: PCWSTR, buffer: PWSTR, size: u32) -> u32 {
    // SAFETY: The caller vouches for the arguments.
    unsafe {
        if get_file_attributes(path) == INVALID_FILE_ATTRIBUTES {
            return 0;
        }
        give(letters(path), buffer, size)
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn get_long_path_name(path: PCWSTR, buffer: PWSTR, size: u32) -> u32 {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        if place::find(&as_path(path)).is_some() {
            same_name(path, buffer, size)
        } else {
            FileSystem::GetLongPathNameW(path, buffer, size)
        }
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn get_short_path_name(path: PCWSTR, buffer: PWSTR, size: u32) -> u32 {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        if place::find(&as_path(path)).is_some() {
            same_name(path, buffer, size)
        } else {
            FileSystem::GetShortPathNameW(path, buffer, size)
        }
    }
}
