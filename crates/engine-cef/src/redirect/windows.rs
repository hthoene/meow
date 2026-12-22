//! Windows: Chromium calls the system through tables in its libraries, where our functions take over.

mod crashes;
mod files;
mod folders;
mod handles;
mod information;
mod library;
mod locks;
mod mapping;
mod pairs;
mod paths;
mod positions;
mod processes;
mod raw;
mod usage;

use std::io;

use tracing::{debug, warn};
use windows_sys::{
    Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_CRC, ERROR_INVALID_NAME, ERROR_INVALID_PARAMETER,
        ERROR_NOT_SAME_DEVICE, ERROR_NOT_SUPPORTED, ERROR_TOO_MANY_OPEN_FILES, SetLastError,
    },
    core::BOOL,
};

use self::library::Replacement;
use super::Role;

pub(super) use self::{
    crashes::{exclude_from_reports, remove_reports},
    paths::inside,
    processes::{create_shared, switch_value},
    usage::is_used,
};

/// Lets Chromium's calls go through here. Has to happen before it starts any thread. `value` is the
/// one of the switch.
pub(super) fn install(role: Role, value: &str) -> io::Result<()> {
    crashes::end_without_report();
    if role != Role::Main {
        processes::receive_shared(role, value)?;
        handles::expect_from_others();
    }
    if library::replace(Some("libcef.dll"), &all_replacements())? == 0 {
        return Err(io::Error::other("Chromium's calls cannot be replaced"));
    }
    // Chromium closes handles through the program that started it, which also starts the processes
    // in the sandbox.
    for library in [None, Some("chrome_elf.dll")] {
        library::replace(library, handles::CLOSING)?;
        library::replace(library, processes::REPLACEMENTS)?;
    }
    Ok(())
}

fn all_replacements() -> Vec<Replacement> {
    [
        files::REPLACEMENTS,
        folders::REPLACEMENTS,
        handles::CLOSING,
        handles::REPLACEMENTS,
        information::REPLACEMENTS,
        locks::REPLACEMENTS,
        mapping::REPLACEMENTS,
        pairs::REPLACEMENTS,
        paths::REPLACEMENTS,
        positions::REPLACEMENTS,
        processes::REPLACEMENTS,
    ]
    .concat()
}

/// A list of [`Replacement`]s for functions with the same name.
macro_rules! replacements {
    ($($name:literal: $function:path),* $(,)?) => {
        &[$(($name, $function as *const std::ffi::c_void)),*]
    };
}
use replacements;

/// What most functions of Windows return.
const FAILED: BOOL = 0;
const DONE: BOOL = 1;

/// Tells Chromium the cause. The caller returns the value that says that the call failed.
fn set_error(cause: &io::Error) {
    let code = cause.raw_os_error().map(i32::cast_unsigned);
    set_code(code.unwrap_or(match cause.kind() {
        io::ErrorKind::InvalidFilename => ERROR_INVALID_NAME,
        io::ErrorKind::InvalidInput => ERROR_INVALID_PARAMETER,
        io::ErrorKind::PermissionDenied => ERROR_ACCESS_DENIED,
        io::ErrorKind::QuotaExceeded => ERROR_TOO_MANY_OPEN_FILES,
        io::ErrorKind::Unsupported => ERROR_NOT_SUPPORTED,
        _ => ERROR_CRC,
    }));
}

#[expect(unsafe_code, reason = "the standard library cannot set the error")]
fn set_code(code: u32) {
    // SAFETY: Every thread has a place for its last error.
    unsafe { SetLastError(code) };
}

fn fail(cause: &io::Error) -> BOOL {
    set_error(cause);
    FAILED
}

fn answer(result: io::Result<()>) -> BOOL {
    result.map_or_else(|cause| fail(&cause), |()| DONE)
}

/// Something that does not work with encrypted files.
fn unsupported() -> BOOL {
    warn!("Chromium asked for something that does not work with encrypted files");
    set_code(ERROR_NOT_SUPPORTED);
    FAILED
}

/// A file cannot get into a profile or out of it without being encrypted or decrypted. Windows says
/// the same about another disk.
fn leaves_profile() -> BOOL {
    debug!("Chromium moves files into a profile or out of it");
    set_code(ERROR_NOT_SAME_DEVICE);
    FAILED
}

/// The result of a function that returns false if it fails.
fn check(result: BOOL) -> io::Result<()> {
    if result == FAILED {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Windows passes large numbers in two parts.
fn joined(high: u32, low: u32) -> u64 {
    u64::from(high) << 32 | u64::from(low)
}

/// The high part and the low one.
fn parts(number: u64) -> (u32, u32) {
    let low = number & u64::from(u32::MAX);
    let convert = |part| u32::try_from(part).unwrap_or(u32::MAX);
    (convert(number >> 32), convert(low))
}
