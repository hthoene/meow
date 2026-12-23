//! Only Windows has to know installed browsers in advance.
#![expect(
    clippy::unnecessary_wraps,
    reason = "Windows can refuse a registration"
)]

use std::{io, path::Path};

pub(crate) fn is_due(_launcher: &Path) -> bool {
    false
}

pub(crate) fn register(_launcher: &Path) -> io::Result<()> {
    Ok(())
}

pub(crate) fn remove_for_old_uninstaller(_launcher: &Path) -> io::Result<()> {
    Ok(())
}
