#[path = "macos/entries.rs"]
mod entries;
#[path = "macos/keychain.rs"]
mod keychain;

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use meow_ui_protocol::BrowserKind;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSBundle, NSString, NSURL};

pub(crate) use self::{
    entries::{create_entry, has_entry, remove_entry},
    keychain::{open_secret, protect_secret},
};
use crate::folder;

pub(crate) fn data_folder() -> Option<PathBuf> {
    Some(folder("HOME")?.join("Library/Application Support/Meow"))
}

pub(crate) fn other_browsers() -> Vec<(BrowserKind, PathBuf)> {
    let Some(home) = folder("HOME") else {
        return Vec::new();
    };
    let support = home.join("Library/Application Support");
    [
        (BrowserKind::Chrome, "Google/Chrome"),
        (BrowserKind::Edge, "Microsoft Edge"),
        (BrowserKind::Firefox, "Firefox"),
        (BrowserKind::Brave, "BraveSoftware/Brave-Browser"),
        (BrowserKind::Vivaldi, "Vivaldi"),
        (BrowserKind::Chromium, "Chromium"),
    ]
    .map(|(kind, path)| (kind, support.join(path)))
    .into()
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

pub(crate) fn program_for(scheme: &str) -> Option<String> {
    let address = NSURL::URLWithString(&NSString::from_str(&format!("{scheme}:x")))?;
    let program = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&address)?;
    let path = PathBuf::from(program.path()?.to_string());
    Some(path.file_stem()?.to_string_lossy().into_owned())
}

pub(crate) fn open_address(address: &str) -> bool {
    let status = Command::new("/usr/bin/open").arg(address).status();
    status.is_ok_and(|status| status.success())
}

/// Only a bundle can open links. Its description has to name `http` and `https`.
pub(crate) fn is_default_browser() -> Option<bool> {
    let own = NSBundle::mainBundle();
    own.bundleIdentifier()?;
    let own = own.bundleURL().path()?;
    let is_used = |scheme| {
        let address = NSURL::URLWithString(&NSString::from_str(&format!("{scheme}://x")));
        let program = address.and_then(|address| {
            NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&address)
        });
        program.and_then(|program| program.path()).as_ref() == Some(&own)
    };
    Some(["http", "https"].into_iter().all(is_used))
}

/// macOS asks the user once for all addresses of websites.
pub(crate) fn choose_default_browser(_program: &Path, _icon: &[u8]) -> bool {
    let own = NSBundle::mainBundle();
    if own.bundleIdentifier().is_none() {
        return false;
    }
    let scheme = NSString::from_str("http");
    NSWorkspace::sharedWorkspace()
        .setDefaultApplicationAtURL_toOpenURLsWithScheme_completionHandler(
            &own.bundleURL(),
            &scheme,
            None,
        );
    true
}

/// Nothing to do: macOS finds bundles on its own.
pub(crate) fn announce_programs() {}
