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

/// Chrome brings its own allocator. CEF is built without it on Linux and uses the one of glibc, which
/// keeps up to eight arenas per processor and raises its thresholds with the size of what a page
/// frees. Pages then hold on to memory long after they loaded. Fixed values stop that. The processes
/// for pages are copies of one that started here, so they inherit them.
#[expect(
    unsafe_code,
    reason = "the standard library does not configure the allocator"
)]
pub(crate) fn return_unused_memory() -> bool {
    const ARENAS: libc::c_int = 2;
    const THRESHOLD_BYTES: libc::c_int = 128 * 1024;
    [
        (libc::M_ARENA_MAX, ARENAS),
        (libc::M_TRIM_THRESHOLD, THRESHOLD_BYTES),
        (libc::M_MMAP_THRESHOLD, THRESHOLD_BYTES),
    ]
    .into_iter()
    // SAFETY: The call takes no pointers, and no other thread uses the allocator yet.
    .all(|(parameter, value)| unsafe { libc::mallopt(parameter, value) == 1 })
}

/// Nothing to do: only Windows asks for this.
pub(crate) fn give_up_foreground() -> bool {
    true
}

#[expect(unsafe_code, reason = "the standard library cannot change priorities")]
pub(crate) fn enter_background() -> bool {
    const LOWEST: libc::c_int = 19;
    // SAFETY: The call takes no pointers. On Linux, 0 stands for the calling thread only.
    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, LOWEST) == 0 }
}
