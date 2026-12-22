//! Lists the content of folders with the names that Chromium knows.

use std::{
    collections::HashMap,
    ffi::c_void,
    iter,
    path::Path,
    ptr::null,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use windows_sys::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, HANDLE, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{
            self, FINDEX_INFO_LEVELS, FINDEX_SEARCH_OPS, FindClose, FindExInfoStandard,
            FindExSearchNameMatch, FindNextFileW, WIN32_FIND_DATAW,
        },
    },
    core::{BOOL, PCWSTR},
};

use super::{
    DONE, FAILED, Replacement,
    information::show_size,
    paths::{as_path, system_text},
    replacements, set_code, set_error,
};
use crate::redirect::place::{self, Place};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    "FindClose": find_close,
    "FindFirstFileExW": find_first_file_ex,
    "FindFirstFileW": find_first_file,
    "FindNextFileW": find_next_file,
];

/// A folder of a protected profile that is being listed.
struct Search {
    place: Place,
    /// Which names Chromium wants, with `*` and `?`. Windows only knows the hidden ones.
    pattern: Vec<char>,
}

type Open = HashMap<usize, Arc<Search>>;

fn open() -> MutexGuard<'static, Option<Open>> {
    static OPEN: Mutex<Option<Open>> = Mutex::new(None);
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn matches(pattern: &[char], name: &[char]) -> bool {
    match (pattern.split_first(), name.split_first()) {
        (None, None) => true,
        (Some(('*', rest)), _) => {
            (0..=name.len()).any(|skipped| matches(rest, name.get(skipped..).unwrap_or_default()))
        }
        (Some(('?', rest)), Some((_, name))) => matches(rest, name),
        (Some((wanted, rest)), Some((letter, name))) => {
            wanted.to_lowercase().eq(letter.to_lowercase()) && matches(rest, name)
        }
        _ => false,
    }
}

impl Search {
    /// Returns false if the entry does not belong to the profile, or Chromium did not ask for it.
    fn show(&self, entry: &mut WIN32_FIND_DATAW) -> bool {
        let letters = entry.cFileName.iter().take_while(|letter| **letter != 0);
        let hidden = String::from_utf16_lossy(&letters.copied().collect::<Vec<_>>());
        let is_folder_itself = matches!(&*hidden, "." | "..");
        let name = if is_folder_itself {
            Some(hidden)
        } else {
            place::show_name(&self.place, &hidden)
        };
        let Some(name) = name.filter(|name| {
            matches(&self.pattern, &name.chars().collect::<Vec<_>>())
                && name.encode_utf16().count() < entry.cFileName.len()
        }) else {
            return false;
        };
        let letters = name.encode_utf16().chain(iter::repeat(0));
        for (target, letter) in entry.cFileName.iter_mut().zip(letters) {
            *target = letter;
        }
        entry.cAlternateFileName = Default::default();
        let (high, low) = (&mut entry.nFileSizeHigh, &mut entry.nFileSizeLow);
        show_size(entry.dwFileAttributes, high, low);
        true
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn find_first_file_ex(
    path: PCWSTR,
    level: FINDEX_INFO_LEVELS,
    entry: *mut c_void,
    operation: FINDEX_SEARCH_OPS,
    filter: *const c_void,
    flags: u32,
) -> HANDLE {
    let find = FileSystem::FindFirstFileExW;
    // SAFETY: Chromium passes a valid path.
    let visible = unsafe { as_path(path) };
    let folder = visible.parent().unwrap_or(Path::new(""));
    let target = match place::find(folder).transpose() {
        Ok(Some(target)) => target,
        Ok(None) => {
            // SAFETY: Chromium passes valid arguments.
            return unsafe { find(path, level, entry, operation, filter, flags) };
        }
        Err(cause) => {
            set_error(&cause);
            return INVALID_HANDLE_VALUE;
        }
    };
    let pattern = visible.file_name().unwrap_or_default().to_string_lossy();
    let search = Search {
        place: target.place,
        pattern: if pattern == "*.*" {
            vec!['*']
        } else {
            pattern.chars().collect()
        },
    };
    let everything = system_text(&target.path.join("*"));
    // SAFETY: The path ends with a zero, and Chromium passes room for an entry.
    unsafe {
        let handle = find(everything.as_ptr(), level, entry, operation, filter, flags);
        if handle == INVALID_HANDLE_VALUE {
            return handle;
        }
        let entry = entry.cast::<WIN32_FIND_DATAW>();
        while !search.show(&mut *entry) {
            if FindNextFileW(handle, entry) == FAILED {
                FindClose(handle);
                set_code(ERROR_FILE_NOT_FOUND);
                return INVALID_HANDLE_VALUE;
            }
        }
        let mut open = open();
        open.get_or_insert_default()
            .insert(handle.addr(), Arc::new(search));
        handle
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn find_first_file(path: PCWSTR, entry: *mut WIN32_FIND_DATAW) -> HANDLE {
    let (level, operation) = (FindExInfoStandard, FindExSearchNameMatch);
    // SAFETY: Chromium passes valid arguments.
    unsafe { find_first_file_ex(path, level, entry.cast(), operation, null(), 0) }
}

/// Leaves out what does not belong to the profile.
#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn find_next_file(handle: HANDLE, entry: *mut WIN32_FIND_DATAW) -> BOOL {
    let search = open()
        .as_ref()
        .and_then(|open| open.get(&handle.addr()).cloned());
    loop {
        // SAFETY: Chromium passes valid arguments.
        let result = unsafe { FindNextFileW(handle, entry) };
        let Some(search) = search.as_ref().filter(|_| result != FAILED) else {
            return result;
        };
        // SAFETY: Windows has written an entry there.
        if search.show(unsafe { &mut *entry }) {
            return DONE;
        }
    }
}

#[expect(unsafe_code, reason = "replaces a function of Windows")]
unsafe extern "system" fn find_close(handle: HANDLE) -> BOOL {
    if let Some(open) = open().as_mut() {
        open.remove(&handle.addr());
    }
    // SAFETY: Chromium gives up the handle.
    unsafe { FindClose(handle) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_find_what_windows_would_find() {
        let matches = |pattern: &str, name: &str| {
            let letters = |text: &str| text.chars().collect::<Vec<_>>();
            matches(&letters(pattern), &letters(name))
        };
        assert!(matches("*", "Cookies"));
        assert!(matches("*.log", "000003.LOG"));
        assert!(matches("data_?", "data_1"));
        assert!(!matches("data_?", "data_10"));
        assert!(!matches("*.log", "LOG"));
    }
}
