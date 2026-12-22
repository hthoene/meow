use std::{
    path::{Path, PathBuf},
    process::Command,
};

use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    Some(folder("HOME")?.join("Library/Application Support/Meow"))
}

/// There is only one way to write a path.
pub(crate) fn usual_path(path: PathBuf) -> PathBuf {
    path
}

/// Nothing to do: the system recognises programs by other means.
pub(crate) fn identify() -> bool {
    true
}

/// Nothing to do: Chromium uses its own allocator here.
pub(crate) fn return_unused_memory() -> bool {
    true
}

/// Nothing to do: only Windows asks for this.
pub(crate) fn give_up_foreground() -> bool {
    true
}

#[expect(unsafe_code, reason = "the standard library cannot change priorities")]
pub(crate) fn enter_background() -> bool {
    // SAFETY: The call takes no pointers and affects only the calling thread.
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_BACKGROUND, 0) == 0 }
}

pub(crate) fn open_file(file: &Path) -> bool {
    let status = Command::new("/usr/bin/open").arg(file).status();
    status.is_ok_and(|status| status.success())
}

pub(crate) fn reveal_file(file: &Path) -> bool {
    let status = Command::new("/usr/bin/open").arg("-R").arg(file).status();
    status.is_ok_and(|status| status.success())
}
