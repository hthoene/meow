//! Moves, copies and links files.

use std::{
    ffi::c_void,
    io,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE},
        Security::SECURITY_ATTRIBUTES,
        Storage::FileSystem::{
            self, CREATE_ALWAYS, CREATE_NEW, FILE_ATTRIBUTE_DIRECTORY, INVALID_FILE_ATTRIBUTES,
            MOVEFILE_COPY_ALLOWED, MOVEFILE_REPLACE_EXISTING, OPEN_EXISTING,
        },
    },
    core::{BOOL, PCWSTR},
};

use super::{
    FAILED, Replacement, answer, check, fail,
    files::{create_file, read_file, write_file},
    handles::close_handle,
    leaves_profile,
    paths::{SystemPath, delete_file, get_file_attributes, system_path},
    replacements,
};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    "CopyFileW": copy_file,
    "CreateHardLinkW": create_hard_link,
    "MoveFileExW": move_file_ex,
    "MoveFileW": move_file,
    "ReplaceFileW": replace_file,
];

/// A file for our own use, encrypted or not.
pub(super) struct Owned(HANDLE);

impl Owned {
    /// # Safety
    ///
    /// The path has to be valid and end with a zero.
    #[expect(unsafe_code, reason = "calls Windows")]
    pub(super) unsafe fn open(path: PCWSTR, access: u32, creation: u32) -> io::Result<Self> {
        let sharing = FileSystem::FILE_SHARE_READ;
        // SAFETY: The caller vouches for the path. Everything else may be missing.
        let handle = unsafe { create_file(path, access, sharing, null(), creation, 0, null_mut()) };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(handle))
    }

    /// Returns 0 at the end.
    #[expect(unsafe_code, reason = "calls Windows")]
    pub(super) fn read(&self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        let mut read = 0;
        // SAFETY: The buffer has this size.
        check(unsafe {
            read_file(
                self.0,
                buffer.as_mut_ptr(),
                count,
                &raw mut read,
                null_mut(),
            )
        })?;
        usize::try_from(read).map_err(io::Error::other)
    }

    #[expect(unsafe_code, reason = "calls Windows")]
    pub(super) fn write(&self, bytes: &[u8]) -> io::Result<()> {
        let count = u32::try_from(bytes.len()).map_err(io::Error::other)?;
        let mut written = 0;
        // SAFETY: There are that many bytes.
        check(unsafe { write_file(self.0, bytes.as_ptr(), count, &raw mut written, null_mut()) })
    }
}

impl Drop for Owned {
    #[expect(unsafe_code, reason = "closes an own handle")]
    fn drop(&mut self) {
        // SAFETY: Nobody else has the handle.
        unsafe { close_handle(self.0) };
    }
}

/// Both paths of a call that moves, copies or links a file. None if one is in another profile or
/// outside, because the content changes between encrypted and readable then.
///
/// # Safety
///
/// Like [`system_path`].
#[expect(unsafe_code, reason = "reads paths of Chromium")]
unsafe fn pair(from: PCWSTR, to: PCWSTR) -> io::Result<Option<(SystemPath, SystemPath)>> {
    // SAFETY: The caller vouches for the paths.
    let (from, to) = unsafe { (system_path(from)?, system_path(to)?) };
    let profile = |path: &SystemPath| path.target.as_ref().map(|target| target.place.name);
    Ok((profile(&from) == profile(&to)).then_some((from, to)))
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn create_hard_link(
    new: PCWSTR,
    existing: PCWSTR,
    security: *const SECURITY_ATTRIBUTES,
) -> BOOL {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        match pair(new, existing) {
            Ok(Some((new, existing))) => {
                FileSystem::CreateHardLinkW(new.as_ptr(), existing.as_ptr(), security)
            }
            Ok(None) => leaves_profile(),
            Err(cause) => fail(&cause),
        }
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn copy_file(from: PCWSTR, to: PCWSTR, only_new: BOOL) -> BOOL {
    // SAFETY: Chromium passes valid paths.
    unsafe {
        match pair(from, to) {
            Ok(Some((from, to))) => FileSystem::CopyFileW(from.as_ptr(), to.as_ptr(), only_new),
            Ok(None) => answer(copy_content(from, to, only_new != FAILED)),
            Err(cause) => fail(&cause),
        }
    }
}

/// # Safety
///
/// Like [`letters`].
#[expect(unsafe_code, reason = "reads paths of Chromium")]
unsafe fn copy_content(from: PCWSTR, to: PCWSTR, only_new: bool) -> io::Result<()> {
    const PART: usize = 1 << 20;
    let creation = if only_new { CREATE_NEW } else { CREATE_ALWAYS };
    // SAFETY: The caller vouches for the paths.
    let (from, to) = unsafe {
        let from = Owned::open(from, GENERIC_READ, OPEN_EXISTING)?;
        (from, Owned::open(to, GENERIC_WRITE, creation)?)
    };
    let mut buffer = vec![0; PART];
    loop {
        let length = from.read(&mut buffer)?;
        if length == 0 {
            return Ok(());
        }
        to.write(buffer.get(..length).unwrap_or_default())?;
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn move_file_ex(from: PCWSTR, to: PCWSTR, flags: u32) -> BOOL {
    // SAFETY: Chromium passes valid paths, or none to remove the file after a restart.
    unsafe {
        match pair(from, if to.is_null() { from } else { to }) {
            Ok(Some((system_from, system_to))) => {
                let to = if to.is_null() { to } else { system_to.as_ptr() };
                FileSystem::MoveFileExW(system_from.as_ptr(), to, flags)
            }
            Ok(None) => move_content(from, to, flags),
            Err(cause) => fail(&cause),
        }
    }
}

/// # Safety
///
/// Like [`letters`].
#[expect(unsafe_code, reason = "reads paths of Chromium")]
unsafe fn move_content(from: PCWSTR, to: PCWSTR, flags: u32) -> BOOL {
    // SAFETY: The caller vouches for the paths.
    unsafe {
        let attributes = get_file_attributes(from);
        if attributes == INVALID_FILE_ATTRIBUTES {
            return FAILED;
        }
        // Like between two disks.
        if flags & MOVEFILE_COPY_ALLOWED == 0 || attributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
            return leaves_profile();
        }
        match copy_content(from, to, flags & MOVEFILE_REPLACE_EXISTING == 0) {
            Ok(()) => delete_file(from),
            Err(cause) => fail(&cause),
        }
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn move_file(from: PCWSTR, to: PCWSTR) -> BOOL {
    // SAFETY: Chromium passes valid paths.
    unsafe { move_file_ex(from, to, MOVEFILE_COPY_ALLOWED) }
}

/// Chromium replaces most of its files with this, and keeps the old one as a backup until then.
#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn replace_file(
    replaced: PCWSTR,
    replacement: PCWSTR,
    backup: PCWSTR,
    flags: u32,
    exclude: *const c_void,
    reserved: *const c_void,
) -> BOOL {
    let other = if backup.is_null() { replaced } else { backup };
    // SAFETY: Chromium passes valid arguments, the backup can be missing.
    unsafe {
        match (pair(replaced, replacement), pair(replaced, other)) {
            (Ok(Some((replaced, replacement))), Ok(Some((_, other)))) => {
                let backup = if backup.is_null() {
                    backup
                } else {
                    other.as_ptr()
                };
                let (replaced, replacement) = (replaced.as_ptr(), replacement.as_ptr());
                FileSystem::ReplaceFileW(replaced, replacement, backup, flags, exclude, reserved)
            }
            (Err(cause), _) | (_, Err(cause)) => fail(&cause),
            _ => leaves_profile(),
        }
    }
}
