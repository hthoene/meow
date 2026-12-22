use std::path::PathBuf;

use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    Some(folder("HOME")?.join("Library/Application Support/Meow"))
}

#[expect(unsafe_code, reason = "the standard library cannot change priorities")]
pub(crate) fn enter_background() -> bool {
    // SAFETY: The call takes no pointers and affects only the calling thread.
    unsafe { libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_BACKGROUND, 0) == 0 }
}
