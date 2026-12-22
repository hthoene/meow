//! Finds the table through which libcef.so calls functions of other libraries.

use std::{
    ffi::{CStr, c_int, c_void},
    io, slice,
};

/// A function of ours by the name of the one that it replaces.
pub(super) type Replacement = (&'static CStr, *const c_void);

const LIBRARY: &[u8] = b"libcef.so";
const PAGE: usize = 4096;

/// Entries of the dynamic section, from the specification of ELF.
const DT_PLTRELSZ: usize = 2;
const DT_STRTAB: usize = 5;
const DT_SYMTAB: usize = 6;
const DT_RELA: usize = 7;
const DT_RELASZ: usize = 8;
const DT_JMPREL: usize = 23;
const SYMBOL_BYTES: usize = 24;

/// A place in the library that the dynamic linker filled with an address.
#[repr(C)]
struct Relocation {
    offset: usize,
    info: usize,
    addend: usize,
}

struct Search<'a> {
    replacements: &'a [Replacement],
    /// None if the library was not there.
    replaced: Option<io::Result<Replaced>>,
}

/// How many places changed.
pub(super) struct Replaced {
    /// In the table of functions from other libraries.
    pub(super) in_table: usize,
    /// Where the library had already kept the address of `close`.
    pub(super) kept: usize,
}

/// Lets the library call our functions. No other thread may run yet.
#[expect(unsafe_code, reason = "changes the table of a loaded library")]
pub(super) fn replace(replacements: &[Replacement]) -> io::Result<Replaced> {
    let mut search = Search {
        replacements,
        replaced: None,
    };
    // SAFETY: The callback gets the pointer to the search only while this call runs.
    unsafe { libc::dl_iterate_phdr(Some(visit), (&raw mut search).cast()) };
    search
        .replaced
        .unwrap_or_else(|| Err(io::ErrorKind::NotFound.into()))
}

#[expect(unsafe_code, reason = "called by the C library")]
unsafe extern "C" fn visit(
    library: *mut libc::dl_phdr_info,
    _: usize,
    search: *mut c_void,
) -> c_int {
    // SAFETY: The C library passes a valid description, and `replace` the search.
    let (library, search) = unsafe { (&*library, &mut *search.cast::<Search<'_>>()) };
    // SAFETY: Names of libraries end with a zero.
    let name = unsafe { CStr::from_ptr(library.dlpi_name) };
    if !name.to_bytes().ends_with(LIBRARY) {
        return 0;
    }
    // SAFETY: The description belongs to a library that stays loaded.
    search.replaced = Some(unsafe {
        replace_in(library, search.replacements).map(|in_table| Replaced {
            in_table,
            kept: replace_kept(library, search.replacements),
        })
    });
    1
}

/// # Safety
///
/// The library has to be loaded and stay so.
#[expect(unsafe_code, reason = "reads the loaded library")]
unsafe fn replace_in(
    library: &libc::dl_phdr_info,
    replacements: &[Replacement],
) -> io::Result<usize> {
    let base = usize::try_from(library.dlpi_addr).map_err(io::Error::other)?;
    // SAFETY: The description has that many entries.
    let parts = unsafe { slice::from_raw_parts(library.dlpi_phdr, library.dlpi_phnum.into()) };
    let dynamic = parts.iter().find(|part| part.p_type == libc::PT_DYNAMIC);
    let dynamic = dynamic.ok_or(io::ErrorKind::InvalidData)?;
    let mut entry = with_offset::<[usize; 2]>(base, dynamic.p_vaddr);
    let mut values = [0; DT_JMPREL + 1];
    loop {
        // SAFETY: The section ends with an entry of zeros.
        let [tag, value] = unsafe { entry.read() };
        if tag == 0 {
            break;
        }
        if let Some(known) = values.get_mut(tag) {
            *known = value;
        }
        // SAFETY: It was not the last one.
        entry = unsafe { entry.add(1) };
    }
    let value = |tag: usize| values.get(tag).copied().unwrap_or_default();
    let mut replaced = 0;
    for (table, bytes) in [
        (value(DT_RELA), value(DT_RELASZ)),
        (value(DT_JMPREL), value(DT_PLTRELSZ)),
    ] {
        if table == 0 {
            continue;
        }
        let count = bytes / size_of::<Relocation>();
        // SAFETY: The section describes a table of this size. glibc made an address of its offset.
        let relocations = unsafe { slice::from_raw_parts(table as *const Relocation, count) };
        for relocation in relocations.iter().filter(|entry| entry.info >> 32 != 0) {
            let symbol = value(DT_SYMTAB) + (relocation.info >> 32) * SYMBOL_BYTES;
            // SAFETY: The relocation names a symbol, which starts with the offset of its name.
            let name = unsafe { (symbol as *const u32).read() };
            let name = value(DT_STRTAB) + usize::try_from(name).map_err(io::Error::other)?;
            // SAFETY: Names of symbols end with a zero.
            let name = unsafe { CStr::from_ptr(name as *const _) };
            let ours = replacements.iter().find(|(known, _)| *known == name);
            if let Some((_, function)) = ours {
                let place = (base + relocation.offset) as *mut *const c_void;
                let is_constant = parts.iter().any(|part| {
                    part.p_type == libc::PT_GNU_RELRO
                        && (part.p_vaddr..part.p_vaddr + part.p_memsz)
                            .contains(&(relocation.offset as u64))
                });
                // SAFETY: The place holds the address of a function with the same signature.
                unsafe { set(place, *function, is_constant)? };
                replaced += 1;
            }
        }
    }
    Ok(replaced)
}

/// Chromium has a function `close` of its own that looks for the one of the C library only once. That
/// already happens while the library loads.
///
/// # Safety
///
/// Like [`replace_in`].
#[expect(unsafe_code, reason = "reads and changes the loaded library")]
unsafe fn replace_kept(library: &libc::dl_phdr_info, replacements: &[Replacement]) -> usize {
    let ours = replacements.iter().find(|(name, _)| *name == c"close");
    let Some((_, ours)) = ours else { return 0 };
    let theirs = libc::close as *const c_void;
    let base = usize::try_from(library.dlpi_addr).unwrap_or_default();
    // SAFETY: The description has that many entries.
    let parts = unsafe { slice::from_raw_parts(library.dlpi_phdr, library.dlpi_phnum.into()) };
    let is_constant = |part: &&libc::Elf64_Phdr| {
        let mut constant = parts
            .iter()
            .filter(|part| part.p_type == libc::PT_GNU_RELRO);
        constant.any(|constant| constant.p_vaddr == part.p_vaddr)
    };
    let is_data =
        |part: &&libc::Elf64_Phdr| part.p_type == libc::PT_LOAD && part.p_flags & libc::PF_W != 0;
    let mut replaced = 0;
    for part in parts
        .iter()
        .filter(is_data)
        .filter(|part| !is_constant(part))
    {
        let start = with_offset::<*const c_void>(base, part.p_vaddr.next_multiple_of(8));
        let bytes = usize::try_from(part.p_memsz).unwrap_or_default();
        for index in 0..(bytes / size_of::<usize>()).saturating_sub(1) {
            // SAFETY: The part is that large, and nobody else uses it yet.
            unsafe {
                let place = start.add(index).cast_mut();
                if place.read() == theirs {
                    place.write(*ours);
                    replaced += 1;
                }
            }
        }
    }
    replaced
}

/// # Safety
///
/// The place has to be in the table of a loaded library, and nobody may read it at the same time.
#[expect(unsafe_code, reason = "writes to the table")]
unsafe fn set(
    place: *mut *const c_void,
    function: *const c_void,
    is_constant: bool,
) -> io::Result<()> {
    let page = (place as usize & !(PAGE - 1)) as *mut c_void;
    let protect = |access| {
        // SAFETY: The page belongs to the library.
        match unsafe { libc::mprotect(page, PAGE, access) } {
            0 => Ok(()),
            _ => Err(io::Error::last_os_error()),
        }
    };
    protect(libc::PROT_READ | libc::PROT_WRITE)?;
    // SAFETY: The page can be written now.
    unsafe { place.write(function) };
    if is_constant {
        protect(libc::PROT_READ)?;
    }
    Ok(())
}

fn with_offset<T>(base: usize, offset: u64) -> *const T {
    base.wrapping_add(usize::try_from(offset).unwrap_or_default()) as *const T
}
