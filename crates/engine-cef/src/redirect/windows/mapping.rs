//! Files that Chromium maps into its memory. It gets a decrypted copy, which goes back to the file when
//! Chromium has finished with a part or asks for that.

use std::{
    collections::HashMap,
    ffi::c_void,
    io,
    ptr::{null, null_mut},
    slice,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use windows_sys::{
    Win32::{
        Foundation::{CloseHandle, ERROR_FILE_INVALID, HANDLE, INVALID_HANDLE_VALUE},
        Security::SECURITY_ATTRIBUTES,
        System::Memory::{
            self, FILE_MAP, FILE_MAP_WRITE, FlushViewOfFile, MEMORY_MAPPED_VIEW_ADDRESS,
            MapViewOfFile, MapViewOfFileEx, PAGE_EXECUTE, PAGE_PROTECTION_FLAGS, PAGE_READWRITE,
            UnmapViewOfFile,
        },
    },
    core::{BOOL, PCSTR, PCWSTR},
};

use super::{
    Replacement, answer, fail,
    handles::{Copy, OpenHandle, find},
    joined, parts,
    raw::FileHandle,
    replacements, set_code, set_error, unsupported,
};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    "CreateFileMappingA": create_file_mapping_a,
    "CreateFileMappingW": create_file_mapping,
    "FlushViewOfFile": flush_view_of_file,
    "MapViewOfFile": map_view_of_file,
    "MapViewOfFileEx": map_view_of_file_ex,
    "UnmapViewOfFile": unmap_view_of_file,
];

/// Memory whose changes belong into a file.
struct Section {
    file: Arc<OpenHandle>,
    /// Chromium may close its own handle first.
    handle: Copy,
    size: usize,
}

/// A part of a [`Section`] in the memory.
#[derive(Clone)]
struct View {
    section: Arc<Section>,
    offset: usize,
    length: usize,
}

#[derive(Default)]
struct Mapped {
    /// By their handles.
    sections: HashMap<usize, Arc<Section>>,
    /// By their addresses.
    views: HashMap<usize, View>,
}

fn mapped() -> MutexGuard<'static, Option<Mapped>> {
    static MAPPED: Mutex<Option<Mapped>> = Mutex::new(None);
    MAPPED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Chromium closes the handle. The parts in the memory stay.
pub(super) fn forget(handle: HANDLE) {
    let section = mapped()
        .as_mut()
        .and_then(|mapped| mapped.sections.remove(&handle.addr()));
    // Closes a handle as well, so not while others wait.
    drop(section);
}

impl View {
    /// # Safety
    ///
    /// The view has to be mapped at this address.
    #[expect(unsafe_code, reason = "reads memory of Chromium")]
    unsafe fn store(&self, address: *const c_void) -> io::Result<()> {
        // SAFETY: The caller vouches for the address.
        let bytes = unsafe { slice::from_raw_parts(address.cast(), self.length) };
        let offset = u64::try_from(self.offset).map_err(io::Error::other)?;
        let content = self.section.file.file.content()?;
        content.write(&self.section.handle.file(), bytes, offset)
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn create_file_mapping(
    handle: HANDLE,
    security: *const SECURITY_ATTRIBUTES,
    access: PAGE_PROTECTION_FLAGS,
    size_high: u32,
    size_low: u32,
    name: PCWSTR,
) -> HANDLE {
    let Some(file) = find(handle).filter(|_| handle != INVALID_HANDLE_VALUE) else {
        let create = Memory::CreateFileMappingW;
        // SAFETY: Chromium passes valid arguments.
        return unsafe { create(handle, security, access, size_high, size_low, name) };
    };
    let wanted = joined(size_high, size_low);
    // SAFETY: Chromium passes valid arguments.
    match unsafe { copy(handle, &file, security, access, wanted) } {
        Ok(section) => {
            set_code(0);
            section
        }
        Err(cause) => {
            set_error(&cause);
            null_mut()
        }
    }
}

/// Creates memory with the content of a file. Others cannot find it by a name.
///
/// # Safety
///
/// `security` has to be valid or null.
#[expect(unsafe_code, reason = "calls Windows")]
unsafe fn copy(
    handle: HANDLE,
    file: &Arc<OpenHandle>,
    security: *const SECURITY_ATTRIBUTES,
    access: PAGE_PROTECTION_FLAGS,
    wanted: u64,
) -> io::Result<HANDLE> {
    /// Values above say how the memory is used.
    const KINDS: u32 = 0xff;
    let access = access & KINDS;
    let changes_file = access == PAGE_READWRITE;
    // SQLite also writes to the file without the memory, and a copy would become old. It can do
    // without. The same is true for a second copy.
    let is_old_soon = file.file.can_write && !changes_file || changes_file && is_mapped(file);
    if is_old_soon || access >= PAGE_EXECUTE {
        return Err(io::ErrorKind::Unsupported.into());
    }
    let raw = FileHandle(handle);
    let content = file.file.content()?;
    let current = content.size(&raw)?;
    let size = if wanted == 0 { current } else { wanted };
    if size == 0 {
        return Err(io::Error::from_raw_os_error(
            ERROR_FILE_INVALID.cast_signed(),
        ));
    }
    if changes_file && size > current {
        content.resize(&raw, size)?;
    }
    let length = usize::try_from(size).map_err(io::Error::other)?;
    let (high, low) = parts(size);
    // SAFETY: The caller vouches for `security`. The memory has this size.
    unsafe {
        let create = Memory::CreateFileMappingW;
        let section = create(
            INVALID_HANDLE_VALUE,
            security,
            PAGE_READWRITE,
            high,
            low,
            null(),
        );
        if section.is_null() {
            return Err(io::Error::last_os_error());
        }
        let result = fill(section, file, &raw, length).and_then(|()| {
            if changes_file {
                keep(section, file, handle, length)?;
            }
            Ok(section)
        });
        if result.is_err() {
            CloseHandle(section);
        }
        result
    }
}

/// # Safety
///
/// The section has to be new and have this size.
#[expect(unsafe_code, reason = "writes into new memory")]
unsafe fn fill(
    section: HANDLE,
    file: &OpenHandle,
    raw: &FileHandle,
    length: usize,
) -> io::Result<()> {
    // SAFETY: Nobody else knows the memory yet.
    unsafe {
        let view = MapViewOfFile(section, FILE_MAP_WRITE, 0, 0, 0);
        if view.Value.is_null() {
            return Err(io::Error::last_os_error());
        }
        let memory = slice::from_raw_parts_mut(view.Value.cast(), length);
        let content = file.file.content();
        let result = content.and_then(|content| content.read(raw, memory, 0));
        UnmapViewOfFile(view);
        result.map(|_| ())
    }
}

fn keep(section: HANDLE, file: &Arc<OpenHandle>, handle: HANDLE, size: usize) -> io::Result<()> {
    let kept = Section {
        file: file.clone(),
        handle: Copy::new(handle)?,
        size,
    };
    let mut mapped = mapped();
    let sections = &mut mapped.get_or_insert_default().sections;
    sections.insert(section.addr(), Arc::new(kept));
    Ok(())
}

fn is_mapped(file: &OpenHandle) -> bool {
    let mapped = mapped();
    let Some(mapped) = mapped.as_ref() else {
        return false;
    };
    let views = mapped.views.values().map(|view| &view.section);
    let mut all = mapped.sections.values().chain(views);
    all.any(|section| section.file.file.is_same(&file.file))
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn create_file_mapping_a(
    handle: HANDLE,
    security: *const SECURITY_ATTRIBUTES,
    access: PAGE_PROTECTION_FLAGS,
    size_high: u32,
    size_low: u32,
    name: PCSTR,
) -> HANDLE {
    if find(handle).is_some() {
        unsupported();
        return null_mut();
    }
    let create = Memory::CreateFileMappingA;
    // SAFETY: Chromium passes valid arguments.
    unsafe { create(handle, security, access, size_high, size_low, name) }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn map_view_of_file(
    section: HANDLE,
    access: FILE_MAP,
    offset_high: u32,
    offset_low: u32,
    length: usize,
) -> MEMORY_MAPPED_VIEW_ADDRESS {
    // SAFETY: Chromium passes valid arguments.
    unsafe { map_view_of_file_ex(section, access, offset_high, offset_low, length, null()) }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn map_view_of_file_ex(
    section: HANDLE,
    access: FILE_MAP,
    offset_high: u32,
    offset_low: u32,
    length: usize,
    address: *const c_void,
) -> MEMORY_MAPPED_VIEW_ADDRESS {
    let map = MapViewOfFileEx;
    // SAFETY: Chromium passes valid arguments.
    let view = unsafe { map(section, access, offset_high, offset_low, length, address) };
    if view.Value.is_null() || access & FILE_MAP_WRITE == 0 {
        return view;
    }
    let mut mapped = mapped();
    let Some(mapped) = mapped.as_mut() else {
        return view;
    };
    if let Some(section) = mapped.sections.get(&section.addr()) {
        let offset = usize::try_from(joined(offset_high, offset_low)).unwrap_or(usize::MAX);
        let rest = section.size.saturating_sub(offset);
        let part = View {
            section: section.clone(),
            offset,
            length: if length == 0 { rest } else { length.min(rest) },
        };
        mapped.views.insert(view.Value.addr(), part);
    }
    view
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn unmap_view_of_file(address: MEMORY_MAPPED_VIEW_ADDRESS) -> BOOL {
    let view = mapped()
        .as_mut()
        .and_then(|mapped| mapped.views.remove(&address.Value.addr()));
    // SAFETY: The view was mapped at this address until now.
    let stored = view.map_or(Ok(()), |view| unsafe { view.store(address.Value) });
    // SAFETY: Chromium passes an address that it does not use any more.
    let result = unsafe { UnmapViewOfFile(address) };
    match stored {
        Ok(()) => result,
        Err(cause) => fail(&cause),
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn flush_view_of_file(address: *const c_void, length: usize) -> BOOL {
    let view = mapped()
        .as_ref()
        .and_then(|mapped| mapped.views.get(&address.addr()).cloned());
    match view {
        // SAFETY: The view is mapped at this address.
        Some(view) => answer(unsafe { view.store(address) }),
        // SAFETY: Chromium passes a valid address.
        None => unsafe { FlushViewOfFile(address, length) },
    }
}
