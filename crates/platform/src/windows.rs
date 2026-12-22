use std::path::PathBuf;

use windows_sys::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
};

use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    // The local folder, because caches must not follow the user to other computers.
    Some(folder("LOCALAPPDATA")?.join("Meow"))
}

#[expect(unsafe_code, reason = "the standard library cannot change priorities")]
pub(crate) fn enter_background() -> bool {
    // SAFETY: The handle stands for the calling thread, is always valid and need not be closed.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) != 0 }
}
