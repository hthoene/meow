//! Files as Windows knows them.

use std::{
    ffi::c_void,
    io,
    mem::zeroed,
    ptr::{null, null_mut},
};

use windows_sys::{
    Wdk::Foundation::{NtQueryObject, ObjectBasicInformation},
    Win32::{
        Foundation::{
            CloseHandle, ERROR_HANDLE_EOF, ERROR_IO_PENDING, GetLastError, HANDLE, STATUS_SUCCESS,
        },
        Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY, FILE_END_OF_FILE_INFO,
            FILE_ID_INFO, FILE_TYPE_DISK, FileEndOfFileInfo, FileIdInfo,
            GetFileInformationByHandle, GetFileInformationByHandleEx, GetFileSizeEx, GetFileType,
            ReadFile, SetFileInformationByHandle, WriteFile,
        },
        System::{
            IO::{GetOverlappedResult, OVERLAPPED},
            Threading::CreateEventW,
            WindowsProgramming::PUBLIC_OBJECT_BASIC_INFORMATION,
        },
    },
    core::BOOL,
};

use super::{FAILED, check, joined, parts};
use crate::redirect::open_files::Identity;
use meow_files::RawFile;

/// A handle that belongs to Chromium.
pub(super) struct FileHandle(pub(super) HANDLE);

/// Keeps the result of a call away from the completion port, if it is the lowest bit of the event.
const NO_COMPLETION: usize = 1;

/// An event for the calls of one thread.
struct Event(HANDLE);

impl Drop for Event {
    #[expect(unsafe_code, reason = "closes an own handle")]
    fn drop(&mut self) {
        // SAFETY: Nobody else has the handle.
        unsafe { CloseHandle(self.0) };
    }
}

thread_local! {
    static EVENT: Event = new_event();
}

#[expect(unsafe_code, reason = "the standard library knows no events")]
fn new_event() -> Event {
    // SAFETY: Without a name and rights, there is nothing that has to be valid.
    Event(unsafe { CreateEventW(null(), 1, 0, null()) })
}

/// Where a call reads or writes, for handles that work in the background and for others.
pub(super) fn at(offset: u64) -> OVERLAPPED {
    let (high, low) = parts(offset);
    let mut overlapped = OVERLAPPED::default();
    overlapped.Anonymous.Anonymous.Offset = low;
    overlapped.Anonymous.Anonymous.OffsetHigh = high;
    overlapped
}

impl FileHandle {
    /// Waits for a call at this offset. Returns how many bytes it read or wrote.
    #[expect(unsafe_code, reason = "calls Windows")]
    fn wait(&self, offset: u64, call: impl Fn(*mut OVERLAPPED) -> BOOL) -> io::Result<usize> {
        let mut overlapped = at(offset);
        let event = EVENT.with(|event| event.0);
        overlapped.hEvent = event.map_addr(|address| address | NO_COMPLETION);
        let mut length = 0;
        // SAFETY: The values live until the call has ended.
        let is_done = unsafe {
            (call(&raw mut overlapped) != FAILED || GetLastError() == ERROR_IO_PENDING)
                && GetOverlappedResult(self.0, &raw const overlapped, &raw mut length, 1) != FAILED
        };
        if is_done {
            return usize::try_from(length).map_err(io::Error::other);
        }
        let cause = io::Error::last_os_error();
        if cause.raw_os_error() == Some(ERROR_HANDLE_EOF.cast_signed()) {
            Ok(0)
        } else {
            Err(cause)
        }
    }

    /// None if it is no file.
    #[expect(unsafe_code, reason = "calls Windows")]
    pub(super) fn identity(&self) -> io::Result<Option<Identity>> {
        // SAFETY: The value consists of numbers and is there for the whole call.
        let found = unsafe {
            if GetFileType(self.0) != FILE_TYPE_DISK {
                return Ok(None);
            }
            let mut found: BY_HANDLE_FILE_INFORMATION = zeroed();
            check(GetFileInformationByHandle(self.0, &raw mut found))?;
            found
        };
        if found.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0 {
            return Ok(None);
        }
        // SAFETY: The value consists of numbers and is there for the whole call.
        let long = unsafe {
            let mut long: FILE_ID_INFO = zeroed();
            let (place, bytes) = ((&raw mut long).cast(), length(size_of_val(&long)));
            let is_known = GetFileInformationByHandleEx(self.0, FileIdInfo, place, bytes);
            (is_known != FAILED).then_some(long)
        };
        // The short number is not unique on every kind of disk, and some know only that one.
        Ok(Some(if let Some(long) = long {
            let file = u128::from_ne_bytes(long.FileId.Identifier);
            (long.VolumeSerialNumber, file)
        } else {
            let file = joined(found.nFileIndexHigh, found.nFileIndexLow);
            (found.dwVolumeSerialNumber.into(), file.into())
        }))
    }

    /// What Chromium may do with it.
    #[expect(unsafe_code, reason = "calls Windows")]
    pub(super) fn access(&self) -> u32 {
        // SAFETY: The value consists of numbers and is there for the whole call.
        unsafe {
            let mut found: PUBLIC_OBJECT_BASIC_INFORMATION = zeroed();
            let bytes = u32::try_from(size_of_val(&found)).unwrap_or_default();
            let place = (&raw mut found).cast::<c_void>();
            let status = NtQueryObject(self.0, ObjectBasicInformation, place, bytes, null_mut());
            if status == STATUS_SUCCESS {
                found.GrantedAccess
            } else {
                0
            }
        }
    }
}

fn length(bytes: usize) -> u32 {
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

fn after(offset: u64, done: usize) -> u64 {
    offset.saturating_add(u64::try_from(done).unwrap_or_default())
}

impl RawFile for FileHandle {
    #[expect(unsafe_code, reason = "calls Windows")]
    fn read_at(&self, buffer: &mut [u8], offset: u64) -> io::Result<usize> {
        let mut done = 0;
        while done < buffer.len() {
            let rest = buffer.get_mut(done..).unwrap_or_default();
            let (start, count) = (rest.as_mut_ptr(), length(rest.len()));
            let read = self.wait(after(offset, done), |overlapped| {
                // SAFETY: Windows writes at most as much as the buffer can hold.
                unsafe { ReadFile(self.0, start, count, null_mut(), overlapped) }
            })?;
            if read == 0 {
                break;
            }
            done += read;
        }
        Ok(done)
    }

    #[expect(unsafe_code, reason = "calls Windows")]
    fn write_at(&self, bytes: &[u8], offset: u64) -> io::Result<()> {
        let mut done = 0;
        while done < bytes.len() {
            let rest = bytes.get(done..).unwrap_or_default();
            let written = self.wait(after(offset, done), |overlapped| {
                let count = length(rest.len());
                // SAFETY: Windows reads only what the slice contains.
                unsafe { WriteFile(self.0, rest.as_ptr(), count, null_mut(), overlapped) }
            })?;
            if written == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            done += written;
        }
        Ok(())
    }

    #[expect(unsafe_code, reason = "calls Windows")]
    fn size(&self) -> io::Result<u64> {
        let mut size = 0;
        // SAFETY: The value is there for the whole call.
        check(unsafe { GetFileSizeEx(self.0, &raw mut size) })?;
        u64::try_from(size).map_err(io::Error::other)
    }

    #[expect(unsafe_code, reason = "calls Windows")]
    fn set_size(&self, size: u64) -> io::Result<()> {
        let end = FILE_END_OF_FILE_INFO {
            EndOfFile: i64::try_from(size).map_err(io::Error::other)?,
        };
        let bytes = length(size_of_val(&end));
        // SAFETY: The value has the type that belongs to the class.
        check(unsafe {
            SetFileInformationByHandle(self.0, FileEndOfFileInfo, (&raw const end).cast(), bytes)
        })
    }
}
