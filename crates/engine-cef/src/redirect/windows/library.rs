//! Finds the tables through which a library calls functions of others.

use std::{
    ffi::{CStr, c_void},
    io, iter,
    ptr::null,
};

use windows_sys::Win32::{
    Foundation::HMODULE,
    System::{
        LibraryLoader::GetModuleHandleW,
        Memory::{PAGE_READWRITE, VirtualProtect},
    },
};

use super::check;

/// A function of ours by the name of the one that it replaces.
pub(super) type Replacement = (&'static str, *const c_void);

/// Offsets from the specification of the format for programs.
const NEW_HEADER: usize = 0x3c;
/// From the new header to the list of tables.
const TABLES: usize = 24 + 112;
const TABLE_BYTES: usize = 8;

/// A table names other libraries. Each entry leads to a list of names and one of addresses.
struct Kind {
    /// The position in the list of tables.
    index: usize,
    entry_bytes: usize,
    names: usize,
    addresses: usize,
}
const IMPORTS: Kind = Kind {
    index: 1,
    entry_bytes: 20,
    names: 0,
    addresses: 16,
};
/// Found by the library when it needs them for the first time.
const DELAYED_IMPORTS: Kind = Kind {
    index: 13,
    entry_bytes: 32,
    names: 16,
    addresses: 12,
};
/// Such functions have a number instead of a name.
const NUMBERED: usize = 1 << 63;
/// A name follows a number that helps to find it.
const HINT_BYTES: usize = 2;

/// Lets a library call our functions, or the program itself without a name. No other thread may run
/// yet. Returns how many places changed.
#[expect(unsafe_code, reason = "changes the tables of a loaded library")]
pub(super) fn replace(library: Option<&str>, replacements: &[Replacement]) -> io::Result<usize> {
    let name: Option<Vec<u16>> =
        library.map(|library| library.encode_utf16().chain(iter::once(0)).collect());
    // SAFETY: The name ends with a zero, or there is none.
    let module = unsafe { GetModuleHandleW(name.as_ref().map_or(null(), Vec::as_ptr)) };
    if module.is_null() {
        return Err(io::Error::last_os_error());
    }
    let library = Library(module);
    // SAFETY: Windows has loaded the library and checked its header.
    unsafe {
        Ok(library.replace_in(&IMPORTS, replacements)?
            + library.replace_in(&DELAYED_IMPORTS, replacements)?)
    }
}

struct Library(HMODULE);

impl Library {
    fn at<T>(&self, offset: usize) -> *const T {
        self.0.cast_const().wrapping_byte_add(offset).cast()
    }

    /// # Safety
    ///
    /// The offset has to come from the library.
    #[expect(unsafe_code, reason = "reads a loaded library")]
    unsafe fn number(&self, offset: usize) -> usize {
        // SAFETY: The caller vouches for the offset.
        let number: u32 = unsafe { self.at::<u32>(offset).read_unaligned() };
        usize::try_from(number).unwrap_or_default()
    }

    /// # Safety
    ///
    /// Nobody may use the tables at the same time.
    #[expect(unsafe_code, reason = "reads and changes a loaded library")]
    unsafe fn replace_in(&self, kind: &Kind, replacements: &[Replacement]) -> io::Result<usize> {
        let mut replaced = 0;
        // SAFETY: The offsets lead from one structure of the library to the next one, up to an entry
        // of zeros at the end of each.
        unsafe {
            let tables = self.number(NEW_HEADER) + TABLES;
            let mut entry = self.number(tables + kind.index * TABLE_BYTES);
            if entry == 0 {
                return Ok(0);
            }
            while self.number(entry + kind.addresses) != 0 {
                let mut name = self.at::<usize>(self.number(entry + kind.names));
                let mut place = self.at::<*const c_void>(self.number(entry + kind.addresses));
                while name.read() != 0 {
                    if let Some(function) = self.replacement(name.read(), replacements) {
                        set(place.cast_mut(), function)?;
                        replaced += 1;
                    }
                    name = name.add(1);
                    place = place.add(1);
                }
                entry += kind.entry_bytes;
            }
        }
        Ok(replaced)
    }

    /// # Safety
    ///
    /// The name has to come from a table of the library.
    #[expect(unsafe_code, reason = "reads a loaded library")]
    unsafe fn replacement(
        &self,
        name: usize,
        replacements: &[Replacement],
    ) -> Option<*const c_void> {
        if name & NUMBERED != 0 {
            return None;
        }
        // SAFETY: Names end with a zero.
        let name = unsafe { CStr::from_ptr(self.at(name + HINT_BYTES)) };
        find(name, replacements)
    }
}

/// Our function for the one with this name.
pub(super) fn find(name: &CStr, replacements: &[Replacement]) -> Option<*const c_void> {
    let mut replacements = replacements.iter();
    let found = replacements.find(|(known, _)| known.as_bytes() == name.to_bytes());
    found.map(|(_, function)| *function)
}

/// # Safety
///
/// The place has to be in a table of a loaded library, and nobody may read it at the same time.
#[expect(unsafe_code, reason = "writes to the table")]
unsafe fn set(place: *mut *const c_void, function: *const c_void) -> io::Result<()> {
    let bytes = size_of::<*const c_void>();
    let mut before = 0;
    // SAFETY: The place belongs to the library and can be written in between.
    unsafe {
        check(VirtualProtect(
            place.cast(),
            bytes,
            PAGE_READWRITE,
            &raw mut before,
        ))?;
        place.write(function);
        check(VirtualProtect(place.cast(), bytes, before, &raw mut before))
    }
}
