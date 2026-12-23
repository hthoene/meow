//! Reads a file that the user chose.

use std::{fs::File, io::Read, path::Path};

use meow_addon_file::{AddOnFile, FileError, MAX_SIZE_BYTES};
use meow_module_api::{ApiVersion, Incompatible};
use meow_ui_protocol::AddOnProblem;
use tracing::warn;

use super::{AddOnFault, AddOnRunner};

/// Checks everything about the file that does not depend on the profile. Takes a while.
pub(crate) fn read(path: &Path, runner: &dyn AddOnRunner) -> Result<AddOnFile, AddOnProblem> {
    let bytes = read_bytes(path)?;
    let file = AddOnFile::parse(bytes, ApiVersion::CURRENT);
    let file = file.and_then(|file| file.check_code().map(|()| file));
    let file = file.map_err(|cause| {
        warn!(%cause, "a chosen file is no add-on that can be used");
        match cause {
            FileError::TooLarge => AddOnProblem::TooLarge,
            FileError::CodeTooLarge | FileError::FunctionTooLarge | FileError::TooManyParts => {
                AddOnProblem::CodeTooLarge
            }
            FileError::Manifest(Incompatible::NeedsApi { .. } | Incompatible::NeedsFeature(_)) => {
                AddOnProblem::NeedsNewerMeow
            }
            _ => AddOnProblem::Invalid,
        }
    })?;
    runner.check(file.bytes()).map_err(|cause| {
        warn!(%cause, "a chosen add-on cannot run");
        match cause {
            AddOnFault::Unavailable => AddOnProblem::Unavailable,
            AddOnFault::Invalid => AddOnProblem::Invalid,
            AddOnFault::Incompatible => AddOnProblem::NeedsNewerMeow,
        }
    })?;
    Ok(file)
}

fn read_bytes(path: &Path) -> Result<Vec<u8>, AddOnProblem> {
    let unreadable = |cause: std::io::Error| {
        warn!(kind = ?cause.kind(), "cannot read a chosen file");
        AddOnProblem::Unreadable
    };
    // Opening something else, such as a pipe, could wait forever.
    if !path.metadata().map_err(unreadable)?.is_file() {
        return Err(AddOnProblem::Unreadable);
    }
    let file = File::open(path).map_err(unreadable)?;
    // One byte more shows that the file is too large, whatever size it reports.
    let limit = u64::try_from(MAX_SIZE_BYTES).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    Ok(bytes)
}
