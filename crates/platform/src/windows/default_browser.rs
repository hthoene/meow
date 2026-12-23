//! Lets the user choose Meow for links. `meow_updater` registers it, and only Windows itself can change
//! the choice.

use std::{
    path::Path,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW},
        UI::Shell::{ASSOCSTR_PROGID, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify},
    },
    w,
};

use super::{associated, open_address};

/// What the registration calls the program for links.
const PROGRAM: &str = "MeowHTML";
/// The page of Meow in the settings of Windows. Older versions show the list of all programs.
const SETTINGS: &str = "ms-settings:defaultapps?registeredAppUser=Meow";

pub(crate) fn is_default_browser() -> Option<bool> {
    let opens = |scheme| associated(scheme, ASSOCSTR_PROGID).is_some_and(|name| name == PROGRAM);
    is_registered().then(|| ["http", "https"].into_iter().all(opens))
}

pub(crate) fn choose_default_browser(_program: &Path, _icon: &[u8]) -> bool {
    is_registered() && open_address(SETTINGS)
}

#[expect(
    unsafe_code,
    reason = "the standard library does not know the registry"
)]
fn is_registered() -> bool {
    // SAFETY: The texts end with a zero and live as long as the program. The call may do without the rest,
    // because only the result matters.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\RegisteredApplications"),
            w!("Meow"),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    result == 0
}

/// Windows keeps a list of all programs, which it reads again now.
#[expect(unsafe_code, reason = "the standard library knows no programs")]
pub(crate) fn announce_programs() {
    // SAFETY: This event has no pointers.
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED.cast_signed(),
            SHCNF_IDLIST,
            null(),
            null(),
        );
    }
}
