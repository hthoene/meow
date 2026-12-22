//! macOS: calls cannot be replaced there yet, so protected profiles are refused.

use std::{ffi::OsString, io, path::Path};

use meow_files::ProfileKey;

pub(crate) fn is_available() -> bool {
    false
}

pub(crate) fn prepare_main() {}

pub(crate) fn set_folders(_profiles: &Path, _protected: &Path) {}

#[expect(clippy::unnecessary_wraps, reason = "it can fail on other systems")]
pub(crate) fn prepare_other(_arguments: &[OsString]) -> io::Result<()> {
    Ok(())
}

pub(crate) fn switch() -> Option<(&'static str, String)> {
    None
}

pub(crate) fn unlock(_folder: &str, _key: &ProfileKey) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

pub(crate) fn remove_reports(_protected: &Path) {}

pub(crate) fn lock(_folder: &str) {}

pub(crate) fn is_used(_folder: &Path) -> bool {
    false
}
