//! Opening, reading and writing.

use std::{
    ffi::c_void,
    io, slice,
    sync::{Arc, PoisonError, atomic::Ordering::Relaxed},
};

use windows_sys::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_HANDLE_EOF, GENERIC_ALL, GENERIC_WRITE, GetLastError, HANDLE,
            INVALID_HANDLE_VALUE, NTSTATUS, STATUS_END_OF_FILE, STATUS_IO_DEVICE_ERROR,
            STATUS_NOT_SUPPORTED, STATUS_SUCCESS,
        },
        Security::SECURITY_ATTRIBUTES,
        Storage::FileSystem::{
            self, CREATE_ALWAYS, FILE_APPEND_DATA, FILE_FLAG_NO_BUFFERING, FILE_FLAG_OVERLAPPED,
            FILE_READ_DATA, FILE_WRITE_DATA, OPEN_ALWAYS, OPEN_EXISTING, TRUNCATE_EXISTING,
        },
        System::{
            IO::{OVERLAPPED, PostQueuedCompletionStatus},
            Threading::SetEvent,
        },
    },
    core::{BOOL, PCWSTR},
};

use super::{
    DONE, Replacement, fail,
    handles::{OpenHandle, find, remember},
    joined,
    paths::{as_path, system_text},
    raw::FileHandle,
    replacements, set_code, set_error,
};
use crate::redirect::{
    open_files::OpenFile,
    place::{self, Target},
};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    "CreateFileW": create_file,
    "NtWriteFile": nt_write_file,
    "ReadFile": read_file,
    "WriteFile": write_file,
];

#[link(name = "ntdll", kind = "raw-dylib")]
#[expect(unsafe_code, reason = "missing in the crate for Windows")]
unsafe extern "system" {
    fn NtWriteFile(
        handle: HANDLE,
        event: HANDLE,
        routine: *const c_void,
        context: *const c_void,
        status: *mut c_void,
        bytes: *const c_void,
        count: u32,
        offset: *const i64,
        key: *const u32,
    ) -> NTSTATUS;
}

/// How Chromium wants to use a file, and how Windows has to open it for that.
struct Access {
    /// Blocks are read before they change. A handle that may write but not append tells another
    /// process that everything goes to the end.
    for_system: u32,
    can_write: bool,
    appends: bool,
}

impl Access {
    fn new(wanted: u32) -> Self {
        let writes = wanted & (GENERIC_WRITE | GENERIC_ALL | FILE_WRITE_DATA) != 0;
        let appends = !writes && wanted & FILE_APPEND_DATA != 0;
        let both = FILE_READ_DATA | FILE_WRITE_DATA;
        let for_system = if appends {
            wanted & !FILE_APPEND_DATA | both
        } else if writes {
            wanted | both | FILE_APPEND_DATA
        } else {
            wanted
        };
        Self {
            for_system,
            can_write: writes || appends,
            appends,
        }
    }

    /// Otherwise the handle is only for looking at names, dates and sizes.
    fn has_content(&self) -> bool {
        const READS: u32 = windows_sys::Win32::Foundation::GENERIC_READ | FILE_READ_DATA;
        self.for_system & (READS | GENERIC_ALL) != 0
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
pub(super) unsafe extern "system" fn create_file(
    path: PCWSTR,
    access: u32,
    sharing: u32,
    security: *const SECURITY_ATTRIBUTES,
    creation: u32,
    flags: u32,
    template: HANDLE,
) -> HANDLE {
    let open = FileSystem::CreateFileW;
    // SAFETY: Chromium passes a valid path.
    let target = match place::find(&unsafe { as_path(path) }).transpose() {
        Ok(Some(target)) => target,
        Ok(None) => {
            // SAFETY: Chromium passes valid arguments.
            return unsafe { open(path, access, sharing, security, creation, flags, template) };
        }
        Err(cause) => {
            set_error(&cause);
            return INVALID_HANDLE_VALUE;
        }
    };
    let access = Access::new(access);
    let is_emptied = matches!(creation, CREATE_ALWAYS | TRUNCATE_EXISTING);
    let creation = match creation {
        CREATE_ALWAYS => OPEN_ALWAYS,
        TRUNCATE_EXISTING => OPEN_EXISTING,
        other => other,
    };
    // The sizes and offsets of encrypted blocks do not fit to those of the disk.
    let system_flags = flags & !FILE_FLAG_NO_BUFFERING;
    let text = system_text(&target.path);
    // SAFETY: Chromium passes valid arguments, and the new path ends with a zero.
    let handle = unsafe {
        let (path, access) = (text.as_ptr(), access.for_system);
        open(
            path,
            access,
            sharing,
            security,
            creation,
            system_flags,
            template,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return handle;
    }
    // Tells whether the file was there before.
    // SAFETY: Every thread has a place for its last error.
    let outcome = unsafe { GetLastError() };
    let is_overlapped = flags & FILE_FLAG_OVERLAPPED != 0;
    if let Err(cause) = adopt(handle, &target, &access, is_emptied, is_overlapped) {
        // SAFETY: Chromium does not learn about the handle.
        unsafe { CloseHandle(handle) };
        set_error(&cause);
        return INVALID_HANDLE_VALUE;
    }
    set_code(outcome);
    handle
}

/// Takes over a file of a protected profile that Windows opened.
fn adopt(
    handle: HANDLE,
    target: &Target,
    access: &Access,
    is_emptied: bool,
    is_overlapped: bool,
) -> io::Result<()> {
    let file = FileHandle(handle);
    let Some(identity) = file.identity()? else {
        return Ok(());
    };
    let place = &target.place;
    let open = if access.has_content() {
        let open = OpenFile::new(place, identity, &file, access.appends, access.can_write)?;
        if is_emptied && access.can_write {
            open.content()?.resize(&file, 0)?;
        }
        open
    } else {
        OpenFile::without_content(place)
    };
    remember(handle, Arc::new(OpenHandle::new(open, is_overlapped)))
}

#[expect(unsafe_code, reason = "reads a structure of Chromium")]
fn offset(overlapped: &OVERLAPPED) -> u64 {
    // SAFETY: Files use this part of the structure.
    let offset = unsafe { overlapped.Anonymous.Anonymous };
    joined(offset.OffsetHigh, offset.Offset)
}

/// Reads or writes at the offset of a call, or at the position of the handle without one.
fn at_offset(
    file: &OpenHandle,
    overlapped: Option<&OVERLAPPED>,
    at_position: impl FnOnce() -> io::Result<usize>,
    at_offset: impl FnOnce(u64) -> io::Result<usize>,
) -> io::Result<usize> {
    let Some(overlapped) = overlapped else {
        return at_position();
    };
    let offset = offset(overlapped);
    let length = at_offset(offset)?;
    if !file.is_overlapped {
        *file.file.position() = offset.saturating_add(u64::try_from(length).unwrap_or_default());
    }
    Ok(length)
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
pub(super) unsafe extern "system" fn read_file(
    handle: HANDLE,
    buffer: *mut u8,
    count: u32,
    read: *mut u32,
    overlapped: *mut OVERLAPPED,
) -> BOOL {
    let Some(file) = find(handle) else {
        // SAFETY: Chromium passes valid arguments.
        return unsafe { FileSystem::ReadFile(handle, buffer, count, read, overlapped) };
    };
    let raw = FileHandle(handle);
    let length = usize::try_from(count).unwrap_or_default();
    let output = if length == 0 {
        &mut []
    } else {
        // SAFETY: Chromium passes a buffer of this size and does not use it during the call.
        unsafe { slice::from_raw_parts_mut(buffer, length) }
    };
    // SAFETY: The structure is valid until Chromium learns that the call has ended.
    let call = unsafe { overlapped.as_ref() };
    let result = if call.is_some() {
        at_offset(
            &file,
            call,
            || Ok(0),
            |offset| file.file.content()?.read(&raw, output, offset),
        )
    } else {
        file.file.read(&raw, output)
    };
    // Only calls with an offset fail at the end of the file.
    let is_end = call.is_some() && length > 0 && matches!(result, Ok(0));
    let result = if is_end {
        Err(io::Error::from_raw_os_error(ERROR_HANDLE_EOF.cast_signed()))
    } else {
        result
    };
    // SAFETY: Chromium passes valid places.
    unsafe { complete(&file, result, read, overlapped) }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
pub(super) unsafe extern "system" fn write_file(
    handle: HANDLE,
    bytes: *const u8,
    count: u32,
    written: *mut u32,
    overlapped: *mut OVERLAPPED,
) -> BOOL {
    /// Stands for the end of the file.
    const END: u64 = u64::MAX;
    let Some(file) = find(handle) else {
        // SAFETY: Chromium passes valid arguments.
        return unsafe { FileSystem::WriteFile(handle, bytes, count, written, overlapped) };
    };
    let raw = FileHandle(handle);
    let length = usize::try_from(count).unwrap_or_default();
    let bytes = if length == 0 {
        &[]
    } else {
        // SAFETY: Chromium passes that many bytes.
        unsafe { slice::from_raw_parts(bytes, length) }
    };
    let write = |offset| {
        let content = file.file.content()?;
        if file.file.appends || offset == END {
            content.append(&raw, bytes)?;
        } else {
            content.write(&raw, bytes, offset)?;
        }
        Ok(length)
    };
    // SAFETY: The structure is valid until Chromium learns that the call has ended.
    let call = unsafe { overlapped.as_ref() };
    let at_position = || file.file.write(&raw, bytes).map(|()| length);
    let result = at_offset(&file, call, at_position, write);
    // SAFETY: Chromium passes valid places.
    unsafe { complete(&file, result, written, overlapped) }
}

/// Tells Chromium the result in all the ways in which Windows does.
///
/// # Safety
///
/// Both places have to be valid or null.
#[expect(unsafe_code, reason = "writes into structures of Chromium")]
unsafe fn complete(
    file: &OpenHandle,
    result: io::Result<usize>,
    length: *mut u32,
    overlapped: *mut OVERLAPPED,
) -> BOOL {
    let done = *result.as_ref().unwrap_or(&0);
    let done_short = u32::try_from(done).unwrap_or(u32::MAX);
    // SAFETY: The caller vouches for the place.
    if let Some(length) = unsafe { length.as_mut() } {
        *length = done_short;
    }
    // SAFETY: See above.
    if let Some(call) = unsafe { overlapped.as_mut() } {
        let is_end =
            |cause: &io::Error| cause.raw_os_error() == Some(ERROR_HANDLE_EOF.cast_signed());
        let status = match &result {
            Ok(_) => STATUS_SUCCESS,
            Err(cause) if is_end(cause) => STATUS_END_OF_FILE,
            Err(_) => STATUS_IO_DEVICE_ERROR,
        };
        call.Internal = usize::from_ne_bytes(i64::from(status).to_ne_bytes());
        call.InternalHigh = done;
        let event = call.hEvent;
        // The lowest bit of an event keeps the result away from the port.
        let wants_port = event.addr() & 1 == 0 && result.is_ok();
        if event.addr() > 1 {
            // SAFETY: Chromium passes a valid event.
            unsafe { SetEvent(event.map_addr(|address| address & !1)) };
        }
        let port = *file.port.lock().unwrap_or_else(PoisonError::into_inner);
        if wants_port
            && file.is_overlapped
            && !file.is_quiet.load(Relaxed)
            && let Some((port, key)) = port
        {
            let port = std::ptr::with_exposed_provenance_mut(port);
            // SAFETY: The port exists as long as Chromium uses the file with it.
            unsafe { PostQueuedCompletionStatus(port, done_short, key, overlapped) };
        }
    }
    match result {
        Ok(_) => DONE,
        Err(cause) => fail(&cause),
    }
}

/// Chromium does not write to files of profiles with it.
#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn nt_write_file(
    handle: HANDLE,
    event: HANDLE,
    routine: *const c_void,
    context: *const c_void,
    status: *mut c_void,
    bytes: *const c_void,
    count: u32,
    offset: *const i64,
    key: *const u32,
) -> NTSTATUS {
    if find(handle).is_some() {
        return STATUS_NOT_SUPPORTED;
    }
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        NtWriteFile(
            handle, event, routine, context, status, bytes, count, offset, key,
        )
    }
}
