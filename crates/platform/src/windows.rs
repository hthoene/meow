#[path = "windows/data_protection.rs"]
mod data_protection;
#[path = "windows/default_browser.rs"]
mod default_browser;
#[path = "windows/entries.rs"]
mod entries;

use std::{
    iter::once,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};

use meow_ui_protocol::BrowserKind;
use windows_sys::{
    Win32::{
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize},
            Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN},
        },
        UI::{
            Shell::{
                ASSOCF_IS_PROTOCOL, ASSOCSTR, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW,
                ILCreateFromPathW, ILFree, SE_ERR_NOASSOC, SHOpenFolderAndSelectItems,
                SetCurrentProcessExplicitAppUserModelID, ShellExecuteW,
            },
            WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow, SW_SHOWNORMAL},
        },
    },
    core::PCWSTR,
    w,
};

pub(crate) use self::{
    data_protection::{open_secret, protect_secret},
    default_browser::{announce_programs, choose_default_browser, is_default_browser},
    entries::{create_entry, has_entry, identify_window, remove_entry},
};
use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    // The local folder, because caches must not follow the user to other computers.
    Some(folder("LOCALAPPDATA")?.join("Meow"))
}

pub(crate) fn other_browsers() -> Vec<(BrowserKind, PathBuf)> {
    let local = folder("LOCALAPPDATA");
    let of_chromium = [
        (BrowserKind::Chrome, r"Google\Chrome\User Data"),
        (BrowserKind::Edge, r"Microsoft\Edge\User Data"),
        (BrowserKind::Brave, r"BraveSoftware\Brave-Browser\User Data"),
        (BrowserKind::Vivaldi, r"Vivaldi\User Data"),
        (BrowserKind::Chromium, r"Chromium\User Data"),
    ];
    let of_chromium = local
        .iter()
        .flat_map(|local| of_chromium.map(|(kind, path)| (kind, local.join(path))));
    let firefox = folder("APPDATA").map(|roaming| roaming.join(r"Mozilla\Firefox"));
    let firefox = firefox.map(|path| (BrowserKind::Firefox, path));
    of_chromium.chain(firefox).collect()
}

/// Programs expect `C:\` instead of `\\?\C:\`, which is what the standard library finds out.
pub(crate) fn usual_path(path: PathBuf) -> PathBuf {
    let usual = path.to_str().and_then(|text| text.strip_prefix(r"\\?\"));
    let on_drive = usual.filter(|text| text.get(1..3) == Some(r":\"));
    on_drive.map(PathBuf::from).unwrap_or(path)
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

/// Allowed for every program, because the one that opens the window does not run yet. The next input of
/// the user ends it.
#[expect(unsafe_code, reason = "the standard library knows no windows")]
pub(crate) fn give_up_foreground() -> bool {
    // SAFETY: The call takes no pointers.
    unsafe { AllowSetForegroundWindow(ASFW_ANY) != 0 }
}

#[expect(unsafe_code, reason = "the standard library cannot change priorities")]
pub(crate) fn enter_background() -> bool {
    // SAFETY: The handle stands for the calling thread, is always valid and need not be closed.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) != 0 }
}

/// Windows asks for a program if none is known for the type.
pub(crate) fn open_file(file: &Path) -> bool {
    let file = with_zero(file);
    with_com(|| match execute(null(), &file) {
        SE_ERR_NOASSOC => execute(w!("openas"), &file) > 32,
        result => result > 32,
    })
}

/// Returns what the system answers. Everything above 32 means success.
#[expect(unsafe_code, reason = "the standard library does not open files")]
fn execute(verb: PCWSTR, file: &[u16]) -> u32 {
    // SAFETY: The texts end with a zero and live until the call returns. Everything else may be null.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb,
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    u32::try_from(result.addr()).unwrap_or(u32::MAX)
}

#[expect(unsafe_code, reason = "the standard library knows no file manager")]
pub(crate) fn reveal_file(file: &Path) -> bool {
    let file = with_zero(file);
    with_com(|| {
        // SAFETY: The text ends with a zero and lives until the call returns.
        let item = unsafe { ILCreateFromPathW(file.as_ptr()) };
        if item.is_null() {
            return false;
        }
        // SAFETY: The item is valid, and without a list the call selects the item itself.
        let result = unsafe { SHOpenFolderAndSelectItems(item, 0, null(), 0) };
        // SAFETY: The item comes from the system and is not used any more.
        unsafe { ILFree(item) };
        result >= 0
    })
}

pub(crate) fn program_for(scheme: &str) -> Option<String> {
    associated(scheme, ASSOCSTR_FRIENDLYAPPNAME)
}

/// What Windows knows about the program that opens addresses with this scheme.
#[expect(unsafe_code, reason = "the standard library knows no programs")]
fn associated(scheme: &str, detail: ASSOCSTR) -> Option<String> {
    const LENGTH: u32 = 260;
    let scheme: Vec<_> = scheme.encode_utf16().chain(once(0)).collect();
    let mut name = [0; LENGTH as usize];
    let mut length = LENGTH;
    // SAFETY: The scheme ends with a zero, and `length` says how much fits into the name. The call may do
    // without the other text.
    let result = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            detail,
            scheme.as_ptr(),
            null(),
            name.as_mut_ptr(),
            &raw mut length,
        )
    };
    // The length includes the zero at the end.
    let end = usize::try_from(length).ok()?.checked_sub(1)?;
    let name = String::from_utf16_lossy(name.get(..end)?);
    (result == 0 && !name.is_empty()).then_some(name)
}

pub(crate) fn open_address(address: &str) -> bool {
    let address: Vec<_> = address.encode_utf16().chain(once(0)).collect();
    with_com(|| execute(w!("open"), &address) > 32)
}

/// Extensions of the shell need COM on the calling thread.
#[expect(unsafe_code, reason = "the standard library does not know COM")]
fn with_com<T>(action: impl FnOnce() -> T) -> T {
    // SAFETY: The first argument has to be null, the second one is a valid mode.
    let is_ready = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED.cast_unsigned()) } >= 0;
    let result = action();
    if is_ready {
        // SAFETY: This belongs to the successful call above on the same thread.
        unsafe { CoUninitialize() };
    }
    result
}

fn with_zero(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(once(0)).collect()
}
