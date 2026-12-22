//! Gives the shared memory to the other processes of Meow. No other program gets it, not even one that
//! Meow starts, and no name leads to it.
//!
//! A process inherits only the handles from a list that Chromium makes. Each list gets one more place
//! with a handle that means nothing. While Meow's own program starts, the one of the memory is there.

use std::{
    ffi::{OsString, c_void},
    io,
    path::Path,
    ptr::{null, null_mut},
    sync::{
        Mutex, OnceLock, PoisonError,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
};

use windows_sys::{
    Win32::{
        Foundation::{
            CloseHandle, DUPLICATE_HANDLE_OPTIONS, DuplicateHandle, GetLastError, HANDLE,
            HANDLE_FLAG_INHERIT, INVALID_HANDLE_VALUE, SetHandleInformation,
        },
        Security::SECURITY_ATTRIBUTES,
        System::{
            Memory::{
                CreateFileMappingW, FILE_MAP, FILE_MAP_READ, FILE_MAP_WRITE, MapViewOfFile,
                PAGE_READWRITE,
            },
            Threading::{
                self, CreateEventW, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
                LPPROC_THREAD_ATTRIBUTE_LIST, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOEXW, STARTUPINFOW,
            },
        },
    },
    core::{BOOL, PCWSTR, PWSTR},
};

use super::{Replacement, check, parts, paths::as_path, replacements, set_code};
use crate::redirect::{
    Role,
    shared::{ALL_BYTES, Public, SECRET_OFFSET, Secret, keep},
};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    "CreateProcessAsUserW": create_process_as_user,
    "CreateProcessW": create_process,
    "DeleteProcThreadAttributeList": delete_attributes,
    "UpdateProcThreadAttribute": update_attribute,
];

/// The handle that other processes get. It can only read.
static FOR_OTHERS: AtomicUsize = AtomicUsize::new(0);
/// Stands at its place in the lists for other programs.
static PLACEHOLDER: AtomicUsize = AtomicUsize::new(0);

/// The lists of the processes that are about to start, by the address of their attributes.
static LISTS: Mutex<Vec<(usize, Box<[usize]>)>> = Mutex::new(Vec::new());

fn as_handle(number: usize) -> HANDLE {
    std::ptr::with_exposed_provenance_mut(number)
}

/// Other processes have the memory at the same number.
pub(in crate::redirect) fn switch_value() -> String {
    FOR_OTHERS.load(Relaxed).to_string()
}

/// Creates the memory. Called once by the main process.
#[expect(unsafe_code, reason = "the standard library knows no shared memory")]
pub(in crate::redirect) fn create_shared() -> io::Result<()> {
    let bytes = u64::try_from(ALL_BYTES).map_err(io::Error::other)?;
    let (high, low) = parts(bytes);
    // SAFETY: Nothing has to be valid, because the memory gets neither rights nor a name.
    let memory = unsafe {
        CreateFileMappingW(
            INVALID_HANDLE_VALUE,
            null(),
            PAGE_READWRITE,
            high,
            low,
            null(),
        )
    };
    if memory.is_null() {
        return Err(io::Error::last_os_error());
    }
    let start = map(memory, FILE_MAP_WRITE, 0, ALL_BYTES)?;
    // SAFETY: The memory is that large, starts with zeros and stays until the process ends. Both parts
    // consist of atomic numbers.
    let (public, secret) = unsafe {
        let secret = start.byte_add(SECRET_OFFSET);
        (&*start.cast::<Public>(), &*secret.cast::<Secret>())
    };
    keep(public, Some(secret));
    let mut for_others = null_mut();
    let inherited = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or_default(),
        lpSecurityDescriptor: null_mut(),
        bInheritHandle: 1,
    };
    // SAFETY: The values are there for the whole calls. The first handle is not needed any more.
    unsafe {
        let own = GetCurrentProcess();
        let options = DUPLICATE_HANDLE_OPTIONS::default();
        let copy = &raw mut for_others;
        check(DuplicateHandle(
            own,
            memory,
            own,
            copy,
            FILE_MAP_READ,
            0,
            options,
        ))?;
        CloseHandle(memory);
        let placeholder = CreateEventW(&raw const inherited, 1, 0, null());
        if placeholder.is_null() {
            return Err(io::Error::last_os_error());
        }
        PLACEHOLDER.store(placeholder.expose_provenance(), Relaxed);
    }
    FOR_OTHERS.store(for_others.expose_provenance(), Relaxed);
    Ok(())
}

/// Takes over the memory that the main process created. Called before Chromium does anything. `value`
/// is the number of the handle.
#[expect(unsafe_code, reason = "the standard library knows no shared memory")]
pub(super) fn receive_shared(role: Role, value: &str) -> io::Result<()> {
    let memory = as_handle(value.parse().map_err(io::Error::other)?);
    let public = map(memory, FILE_MAP_READ, 0, size_of::<Public>())?;
    // SAFETY: The main process has created the memory with this content. It is never unmapped.
    let public = unsafe { &*public.cast::<Public>() };
    let secret = if role == Role::OpensFiles {
        let secret = map(memory, FILE_MAP_READ, SECRET_OFFSET, size_of::<Secret>())?;
        // SAFETY: See above.
        Some(unsafe { &*secret.cast::<Secret>() })
    } else {
        None
    };
    keep(public, secret);
    // Nobody gets at the rest any more once the memory is closed.
    // SAFETY: Only this function knows the handle.
    check(unsafe { CloseHandle(memory) })
}

#[expect(unsafe_code, reason = "the standard library knows no shared memory")]
fn map(memory: HANDLE, access: FILE_MAP, offset: usize, bytes: usize) -> io::Result<*mut c_void> {
    let (high, low) = parts(u64::try_from(offset).map_err(io::Error::other)?);
    // SAFETY: Windows chooses a free place.
    let start = unsafe { MapViewOfFile(memory, access, high, low, bytes) };
    if start.Value.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(start.Value)
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn update_attribute(
    attributes: LPPROC_THREAD_ATTRIBUTE_LIST,
    flags: u32,
    attribute: usize,
    value: *const c_void,
    bytes: usize,
    previous: *mut c_void,
    returned: *const usize,
) -> BOOL {
    let update = Threading::UpdateProcThreadAttribute;
    let placeholder = PLACEHOLDER.load(Relaxed);
    let is_list = usize::try_from(PROC_THREAD_ATTRIBUTE_HANDLE_LIST) == Ok(attribute);
    if !is_list || value.is_null() || placeholder == 0 {
        // SAFETY: Chromium passes valid arguments.
        return unsafe {
            update(
                attributes, flags, attribute, value, bytes, previous, returned,
            )
        };
    }
    let count = bytes / size_of::<HANDLE>();
    // SAFETY: The list has this size.
    let wanted = unsafe { std::slice::from_raw_parts(value.cast::<HANDLE>(), count) };
    let handles = wanted.iter().map(|handle| handle.expose_provenance());
    let handles: Box<[usize]> = handles.chain([placeholder]).collect();
    let bytes = size_of_val(&*handles);
    let value = handles.as_ptr().cast();
    let mut lists = LISTS.lock().unwrap_or_else(PoisonError::into_inner);
    lists.retain(|(known, _)| *known != attributes.addr());
    // Windows reads the list only when the process starts.
    lists.push((attributes.addr(), handles));
    // SAFETY: The list stays until the attributes are deleted.
    unsafe {
        update(
            attributes, flags, attribute, value, bytes, previous, returned,
        )
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn delete_attributes(attributes: LPPROC_THREAD_ATTRIBUTE_LIST) {
    // SAFETY: Chromium passes valid attributes.
    unsafe { Threading::DeleteProcThreadAttributeList(attributes) };
    let mut lists = LISTS.lock().unwrap_or_else(PoisonError::into_inner);
    lists.retain(|(known, _)| *known != attributes.addr());
}

/// Whether Meow's own program starts. Without a path, it is the first part of the command line.
fn is_own_program(program: &Path, command_line: &Path) -> bool {
    static OWN: OnceLock<Option<OsString>> = OnceLock::new();
    let own = OWN.get_or_init(|| Some(std::env::current_exe().ok()?.into_os_string()));
    let command_line = command_line.to_string_lossy();
    let first = match command_line.strip_prefix('"') {
        Some(rest) => rest.split('"').next(),
        None => command_line.split(' ').next(),
    };
    let started = if program.as_os_str().is_empty() {
        first.unwrap_or_default().into()
    } else {
        program.as_os_str().to_owned()
    };
    own.as_ref()
        .is_some_and(|own| own.eq_ignore_ascii_case(&started))
}

/// Runs `create`. If it starts Meow's own program, that one inherits the memory.
///
/// # Safety
///
/// The arguments have to be those of the call.
#[expect(unsafe_code, reason = "reads structures of Chromium")]
unsafe fn start(
    program: PCWSTR,
    command_line: PWSTR,
    flags: PROCESS_CREATION_FLAGS,
    startup: *const STARTUPINFOW,
    create: impl FnOnce() -> BOOL,
) -> BOOL {
    let memory = FOR_OTHERS.load(Relaxed);
    // SAFETY: The caller vouches for the texts.
    let is_own = unsafe { is_own_program(&as_path(program), &as_path(command_line)) };
    if memory == 0 || !is_own || flags & EXTENDED_STARTUPINFO_PRESENT == 0 {
        return create();
    }
    // SAFETY: The flag says that it is this structure.
    let attributes = unsafe { (*startup.cast::<STARTUPINFOEXW>()).lpAttributeList };
    // Nobody else starts a process as long as this one is locked.
    let mut lists = LISTS.lock().unwrap_or_else(PoisonError::into_inner);
    let mut known = lists.iter_mut();
    let list = known.find(|(known, _)| *known == attributes.addr());
    let Some(place) = list.and_then(|(_, handles)| handles.last_mut()) else {
        drop(lists);
        return create();
    };
    let placeholder = std::mem::replace(place, memory);
    // SAFETY: The handle belongs to this process.
    unsafe { SetHandleInformation(as_handle(memory), HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) };
    let result = create();
    // SAFETY: Every thread has a place for its last error. See above for the handle.
    let error = unsafe {
        let error = GetLastError();
        SetHandleInformation(as_handle(memory), HANDLE_FLAG_INHERIT, 0);
        error
    };
    *place = placeholder;
    set_code(error);
    result
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn create_process(
    program: PCWSTR,
    command_line: PWSTR,
    process_security: *const SECURITY_ATTRIBUTES,
    thread_security: *const SECURITY_ATTRIBUTES,
    inherits: BOOL,
    flags: PROCESS_CREATION_FLAGS,
    environment: *const c_void,
    folder: PCWSTR,
    startup: *const STARTUPINFOW,
    created: *mut PROCESS_INFORMATION,
) -> BOOL {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        start(program, command_line, flags, startup, || {
            Threading::CreateProcessW(
                program,
                command_line,
                process_security,
                thread_security,
                inherits,
                flags,
                environment,
                folder,
                startup,
                created,
            )
        })
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn create_process_as_user(
    token: HANDLE,
    program: PCWSTR,
    command_line: PWSTR,
    process_security: *const SECURITY_ATTRIBUTES,
    thread_security: *const SECURITY_ATTRIBUTES,
    inherits: BOOL,
    flags: PROCESS_CREATION_FLAGS,
    environment: *const c_void,
    folder: PCWSTR,
    startup: *const STARTUPINFOW,
    created: *mut PROCESS_INFORMATION,
) -> BOOL {
    // SAFETY: Chromium passes valid arguments.
    unsafe {
        start(program, command_line, flags, startup, || {
            Threading::CreateProcessAsUserW(
                token,
                program,
                command_line,
                process_security,
                thread_security,
                inherits,
                flags,
                environment,
                folder,
                startup,
                created,
            )
        })
    }
}
