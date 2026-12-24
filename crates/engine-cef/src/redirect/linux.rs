//! Linux: Chromium calls the C library through a table in libcef.so, where our functions take over.

mod descriptors;
mod direct_calls;
mod files;
mod folders;
mod library;
mod mapping;
mod messages;
mod paths;
mod processes;
mod status;
mod streams;
mod temporary;
#[cfg(test)]
#[expect(unsafe_code, reason = "calls what replaces the C library")]
mod tests;

use std::{ffi::c_int, io, ptr::null_mut};

use self::library::Replacement;
use super::Role;

pub(super) use self::{
    paths::inside,
    processes::{create_shared, is_used, switch_value},
};

/// Lets Chromium's calls go through here. Has to happen before it starts any thread.
pub(super) fn install(role: Role, _value: &str) -> io::Result<()> {
    prevent_core_dumps();
    if role != Role::Main {
        processes::receive_shared(role)?;
    }
    let replaced = library::replace(&all_replacements())?;
    if replaced.in_table == 0 {
        return Err(io::Error::other("Chromium's calls cannot be replaced"));
    }
    if replaced.kept > 0 {
        descriptors::confirm_close();
    }
    Ok(())
}

/// A dump of the memory would contain pages, passwords and keys.
#[expect(unsafe_code, reason = "the standard library knows no limits")]
fn prevent_core_dumps() {
    // Programs that collect dumps ignore a limit of 0, but not this one.
    let limit = libc::rlimit {
        rlim_cur: 1,
        rlim_max: 1,
    };
    // SAFETY: The limit is valid. If the system refuses it, everything else still works.
    unsafe { libc::setrlimit(libc::RLIMIT_CORE, &raw const limit) };
}

/// Nothing to do: every process has said so for itself.
#[expect(clippy::unnecessary_wraps, reason = "it can fail on other systems")]
pub(super) fn exclude_from_reports() -> io::Result<()> {
    Ok(())
}

#[expect(clippy::unnecessary_wraps, reason = "it can fail on other systems")]
pub(super) fn remove_reports() -> io::Result<()> {
    Ok(())
}

fn all_replacements() -> Vec<Replacement> {
    [
        descriptors::REPLACEMENTS,
        direct_calls::REPLACEMENTS,
        files::REPLACEMENTS,
        folders::REPLACEMENTS,
        mapping::REPLACEMENTS,
        messages::REPLACEMENTS,
        paths::REPLACEMENTS,
        processes::REPLACEMENTS,
        status::REPLACEMENTS,
        streams::REPLACEMENTS,
        temporary::REPLACEMENTS,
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

/// A value that says that a call failed, together with `errno`.
trait Failure {
    const VALUE: Self;
}

impl Failure for c_int {
    const VALUE: Self = -1;
}

impl Failure for i64 {
    const VALUE: Self = -1;
}

impl Failure for isize {
    const VALUE: Self = -1;
}

impl<T> Failure for *mut T {
    const VALUE: Self = null_mut();
}

/// What Chromium gets for a failed call.
fn fail<T: Failure>(cause: &io::Error) -> T {
    let code = cause.raw_os_error().unwrap_or(match cause.kind() {
        io::ErrorKind::InvalidFilename => libc::ENAMETOOLONG,
        io::ErrorKind::InvalidInput => libc::EINVAL,
        io::ErrorKind::PermissionDenied => libc::EACCES,
        io::ErrorKind::QuotaExceeded => libc::EMFILE,
        _ => libc::EIO,
    });
    fail_with(code)
}

#[expect(unsafe_code, reason = "the standard library cannot set the error")]
fn fail_with<T: Failure>(code: c_int) -> T {
    // SAFETY: Every thread has a place for its last error.
    unsafe { *libc::__errno_location() = code };
    T::VALUE
}

fn answer<T: Failure>(result: io::Result<T>) -> T {
    result.unwrap_or_else(|cause| fail(&cause))
}
