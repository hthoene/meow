use std::path::PathBuf;

use windows_sys::{
    Win32::{
        System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN},
        UI::Shell::SetCurrentProcessExplicitAppUserModelID,
    },
    w,
};

use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    // The local folder, because caches must not follow the user to other computers.
    Some(folder("LOCALAPPDATA")?.join("Meow"))
}

/// The shortcuts of the installer have the same identity. An icon in the taskbar therefore starts the
/// launcher and not the version that was running when the user pinned it.
#[expect(unsafe_code, reason = "the standard library knows no identities")]
pub(crate) fn identify() -> bool {
    // SAFETY: The text ends with a zero and lives as long as the program.
    unsafe { SetCurrentProcessExplicitAppUserModelID(w!("Meow.Meow")) >= 0 }
}

/// Nothing to do: Chromium uses its own allocator here.
pub(crate) fn return_unused_memory() -> bool {
    true
}

#[expect(unsafe_code, reason = "the standard library cannot change priorities")]
pub(crate) fn enter_background() -> bool {
    // SAFETY: The handle stands for the calling thread, is always valid and need not be closed.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) != 0 }
}
