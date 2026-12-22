//! Which handles lead to encrypted files, also after they were copied, sent or closed.

use std::{
    ffi::{CStr, c_char, c_void},
    io,
    ptr::null_mut,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

use meow_files::RawFile;
use windows_sys::{
    Win32::{
        Foundation::{
            self, DUPLICATE_CLOSE_SOURCE, GetLastError, HANDLE, HMODULE, NTSTATUS, SetLastError,
        },
        Storage::FileSystem::{
            self, FILE_APPEND_DATA, FILE_BEGIN, FILE_CURRENT, FILE_WRITE_DATA, SetFilePointerEx,
        },
        System::{
            IO, LibraryLoader,
            Threading::{GetCurrentProcess, GetCurrentProcessId, GetProcessId},
            WindowsProgramming::FILE_SKIP_COMPLETION_PORT_ON_SUCCESS,
        },
    },
    core::{BOOL, PCSTR},
};

use super::{
    FAILED, Replacement, all_replacements, answer, fail, library, mapping, raw::FileHandle,
    replacements,
};
use crate::redirect::{
    open_files::{OpenFile, Table},
    shared::{self, Name},
};

/// Every library of Chromium needs these, because one closes what another opened.
pub(super) const CLOSING: &[Replacement] = replacements![
    "CloseHandle": close_handle,
    "NtClose": nt_close,
    "DuplicateHandle": duplicate_handle,
];

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    "CreateIoCompletionPort": create_io_completion_port,
    "GetProcAddress": get_proc_address,
    "SetFileCompletionNotificationModes": set_file_completion_notification_modes,
];

#[link(name = "ntdll", kind = "raw-dylib")]
#[expect(unsafe_code, reason = "missing in the crate for Windows")]
unsafe extern "system" {
    fn NtClose(handle: HANDLE) -> NTSTATUS;
}

/// An open file, and how Chromium learns that a call has ended.
pub(super) struct OpenHandle {
    pub(super) file: OpenFile,
    /// Calls may end in the background, and need an offset.
    pub(super) is_overlapped: bool,
    /// The address of a port that gets the results, and what Chromium recognises the file by.
    pub(super) port: Mutex<Option<(usize, usize)>>,
    /// The port does not get results that were there at once.
    pub(super) is_quiet: AtomicBool,
}

impl OpenHandle {
    pub(super) fn new(file: OpenFile, is_overlapped: bool) -> Self {
        Self {
            file,
            is_overlapped,
            port: Mutex::new(None),
            is_quiet: AtomicBool::new(false),
        }
    }
}

/// Windows allows far more, but gives low numbers first.
const MAX_HANDLES: usize = 1 << 17;
static OPEN: Table<OpenHandle, MAX_HANDLES> = Table::new();

/// Whether this process gets files that others opened.
static RECEIVES: AtomicBool = AtomicBool::new(false);

/// The main process opens all of its files itself. Others get theirs without any call that tells.
pub(super) fn expect_from_others() {
    RECEIVES.store(true, Relaxed);
}

/// The two lowest bits are always 0.
fn index(handle: HANDLE) -> usize {
    handle.addr() >> 2
}

pub(super) fn find(handle: HANDLE) -> Option<Arc<OpenHandle>> {
    let known = OPEN.get(index(handle));
    if known.is_some() || !RECEIVES.load(Relaxed) || shared::active().is_none() {
        return known;
    }
    receive(handle)
}

/// Looks at a handle for the first time, without leaving a trace.
#[expect(unsafe_code, reason = "calls Windows")]
fn receive(handle: HANDLE) -> Option<Arc<OpenHandle>> {
    // SAFETY: Every thread has a place for its last error.
    let error = unsafe { GetLastError() };
    let file = FileHandle(handle);
    let identity = file.identity().ok().flatten();
    let received = identity.and_then(|identity| {
        let mut position = 0;
        // SAFETY: The value is there for the whole call.
        let is_moved =
            unsafe { SetFilePointerEx(handle, 0, &raw mut position, FILE_CURRENT) } != FAILED;
        let access = file.access();
        let can_write = access & FILE_WRITE_DATA != 0;
        let appends = can_write && access & FILE_APPEND_DATA == 0;
        let received = OpenFile::received(identity, &file, appends, can_write);
        if is_moved {
            // SAFETY: Nobody wants to know the new position.
            unsafe { SetFilePointerEx(handle, position, null_mut(), FILE_BEGIN) };
        }
        received
    });
    let received = received.map(|file| Arc::new(OpenHandle::new(file, false)));
    if let Some(received) = &received {
        // Without a place, the next call looks again.
        let _kept = remember(handle, received.clone()).is_ok();
    }
    // SAFETY: See above.
    unsafe { SetLastError(error) };
    received
}

/// Fails if there are too many handles.
pub(super) fn remember(handle: HANDLE, file: Arc<OpenHandle>) -> io::Result<()> {
    OPEN.set(index(handle), file)
}

fn forget(handle: HANDLE) {
    OPEN.remove(index(handle));
}

/// Whether this process still has files of a profile open.
pub(super) fn has_profile(name: &Name) -> bool {
    OPEN.any(|handle| handle.file.belongs_to(name))
}

/// An own copy of a handle that leads to the same file.
pub(super) struct Copy(usize);

impl Copy {
    #[expect(unsafe_code, reason = "calls Windows")]
    pub(super) fn new(handle: HANDLE) -> io::Result<Self> {
        let mut copy = null_mut();
        // SAFETY: The value is there for the whole call.
        super::check(unsafe {
            let own = GetCurrentProcess();
            let options = Foundation::DUPLICATE_SAME_ACCESS;
            Foundation::DuplicateHandle(own, handle, own, &raw mut copy, 0, 0, options)
        })?;
        Ok(Self(copy.expose_provenance()))
    }

    pub(super) fn file(&self) -> FileHandle {
        FileHandle(std::ptr::with_exposed_provenance_mut(self.0))
    }
}

impl Drop for Copy {
    #[expect(unsafe_code, reason = "closes an own handle")]
    fn drop(&mut self) {
        // SAFETY: Nobody else has the copy.
        unsafe { Foundation::CloseHandle(self.file().0) };
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
pub(super) unsafe extern "system" fn close_handle(handle: HANDLE) -> BOOL {
    forget(handle);
    mapping::forget(handle);
    // SAFETY: Whoever calls this gives up the handle.
    unsafe { Foundation::CloseHandle(handle) }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn nt_close(handle: HANDLE) -> NTSTATUS {
    forget(handle);
    mapping::forget(handle);
    // SAFETY: Whoever calls this gives up the handle.
    unsafe { NtClose(handle) }
}

#[expect(unsafe_code, reason = "calls Windows")]
fn is_own_process(process: HANDLE) -> bool {
    // SAFETY: Chromium passes a valid handle.
    unsafe { process == GetCurrentProcess() || GetProcessId(process) == GetCurrentProcessId() }
}

/// Files can go to another process, for example those of a page.
#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn duplicate_handle(
    from: HANDLE,
    handle: HANDLE,
    to: HANDLE,
    copy: *mut HANDLE,
    access: u32,
    inherits: BOOL,
    options: u32,
) -> BOOL {
    let may_be_ours = shared::active().is_some() && is_own_process(from);
    let file = may_be_ours.then(|| find(handle)).flatten();
    let stays = file.is_none() || is_own_process(to);
    if let Some(file) = file.as_ref().filter(|_| !stays)
        && let Err(cause) = file.file.hand_over()
    {
        return fail(&cause);
    }
    if options & DUPLICATE_CLOSE_SOURCE != 0 && is_own_process(from) {
        forget(handle);
    }
    let duplicate = Foundation::DuplicateHandle;
    // SAFETY: Chromium passes valid arguments.
    let result = unsafe { duplicate(from, handle, to, copy, access, inherits, options) };
    if result == FAILED || copy.is_null() {
        return result;
    }
    if let Some(file) = file.filter(|_| stays) {
        // SAFETY: Windows has written the copy there.
        let copy = unsafe { *copy };
        if let Err(cause) = remember(copy, file) {
            // SAFETY: Chromium does not learn about the copy.
            unsafe { Foundation::CloseHandle(copy) };
            return fail(&cause);
        }
    }
    result
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn create_io_completion_port(
    handle: HANDLE,
    port: HANDLE,
    key: usize,
    threads: u32,
) -> HANDLE {
    // SAFETY: Chromium passes valid arguments.
    let port = unsafe { IO::CreateIoCompletionPort(handle, port, key, threads) };
    if let Some(file) = find(handle).filter(|_| !port.is_null()) {
        let mut known = file.port.lock().unwrap_or_else(PoisonError::into_inner);
        *known = Some((port.expose_provenance(), key));
    }
    port
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn set_file_completion_notification_modes(
    handle: HANDLE,
    modes: u8,
) -> BOOL {
    if let Some(file) = find(handle) {
        let is_quiet = u32::from(modes) & FILE_SKIP_COMPLETION_PORT_ON_SUCCESS != 0;
        file.is_quiet.store(is_quiet, Relaxed);
    }
    // SAFETY: Chromium passes valid arguments.
    unsafe { FileSystem::SetFileCompletionNotificationModes(handle, modes) }
}

/// Chromium looks for some functions only while it runs. It must not get around ours that way.
#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn get_proc_address(library: HMODULE, name: PCSTR) -> Option<Found> {
    // SAFETY: Chromium passes valid arguments.
    let found = unsafe { LibraryLoader::GetProcAddress(library, name) }?;
    // Smaller values are numbers instead of names.
    if u16::try_from(name.addr()).is_ok() {
        return Some(found);
    }
    // SAFETY: Names end with a zero.
    let name = unsafe { CStr::from_ptr(name.cast::<c_char>()) };
    let Some(ours) = library::find(name, &all_replacements()) else {
        return Some(found);
    };
    // SAFETY: Both are addresses of functions with the same signature.
    Some(unsafe { std::mem::transmute::<*const c_void, Found>(ours) })
}

type Found = unsafe extern "system" fn() -> isize;

/// The size for a handle, if it leads to an encrypted file.
pub(super) fn size(handle: HANDLE) -> Option<io::Result<u64>> {
    let file = find(handle)?;
    let physical = FileHandle(handle).size();
    drop(file);
    Some(physical.map(meow_files::visible_size))
}

/// Changes the size of the content.
pub(super) fn resize(handle: HANDLE, file: &OpenHandle, size: u64) -> BOOL {
    let content = file.file.content();
    answer(content.and_then(|content| content.resize(&FileHandle(handle), size)))
}
