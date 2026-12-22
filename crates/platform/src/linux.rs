use std::path::PathBuf;

use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    let data = folder("XDG_DATA_HOME").or_else(|| Some(folder("HOME")?.join(".local/share")))?;
    Some(data.join("meow"))
}

/// Nothing to do: the system recognises programs by other means.
pub(crate) fn identify() -> bool {
    true
}

#[expect(unsafe_code, reason = "the standard library cannot change priorities")]
pub(crate) fn enter_background() -> bool {
    const LOWEST: libc::c_int = 19;
    // SAFETY: The call takes no pointers. On Linux, 0 stands for the calling thread only.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, LOWEST) == 0 }
}
