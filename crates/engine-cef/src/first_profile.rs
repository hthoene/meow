//! The profile that Chromium opens on its own when it starts, and keeps open until it ends.
//!
//! Chromium takes the one that was used last. It asks for that again and again, also for windows that
//! store nothing, and expects the same answer when they close. So the answer never changes while it
//! runs. It is the profile that opens first anyway, because another one would take more time and
//! memory, or an empty one of Chromium if a password comes first.

use std::{cell::Cell, ffi::OsStr, fs, io, path::Path};

use cef::{
    CefString, CommandLine, ImplCommandLine, ImplPreferenceManager, ImplPreferenceObserver,
    PreferenceObserver, Registration, WrapPreferenceObserver, preference_manager_get_global,
    rc::Rc, wrap_preference_observer,
};
use serde_json::Value;

use crate::{
    privacy,
    state::{Job, post},
};

/// Chromium's own profile. Meow does not use it.
const UNUSED: &str = "Default";
/// Extensions of other programs would run in there without anyone being asked, and Safe Browsing asks
/// Google for its lists as soon as one profile has it on.
const UNUSED_PREFERENCES: &str =
    r#"{"extensions":{"block_external_extensions":true},"safebrowsing":{"enabled":false}}"#;
const LAST_USED: &str = "profile.last_used";

/// Has to happen before Chromium starts, because it looks for extensions right away.
pub(crate) fn prepare_unused(profiles: &Path) -> io::Result<()> {
    let folder = profiles.join(UNUSED);
    let preferences = folder.join("Preferences");
    if is_prepared(&preferences) {
        return Ok(());
    }
    fs::create_dir_all(folder)?;
    fs::write(preferences, UNUSED_PREFERENCES)
}

/// Earlier versions left Safe Browsing on.
fn is_prepared(preferences: &Path) -> bool {
    let stored = fs::read(preferences).ok();
    let stored = stored.and_then(|json| serde_json::from_slice::<Value>(&json).ok());
    stored.is_some_and(|stored| stored.pointer("/safebrowsing/enabled") == Some(&false.into()))
}

pub(crate) struct FirstProfile {
    /// The name of its folder.
    name: String,
    /// Watches as long as it exists.
    watch: Cell<Option<Registration>>,
}

impl FirstProfile {
    /// `folder` is the one of the profile that opens first. A new one has none yet.
    pub(crate) fn new(folder: Option<&Path>) -> Self {
        let folder = folder.filter(|folder| folder.is_dir());
        let name = folder.and_then(Path::file_name).and_then(OsStr::to_str);
        Self {
            name: name.unwrap_or(UNUSED).to_owned(),
            watch: Cell::default(),
        }
    }

    pub(crate) fn configure(&self, command_line: &CommandLine) {
        let switch = CefString::from("profile-directory");
        let name = CefString::from(self.name.as_str());
        command_line.append_switch_with_value(Some(&switch), Some(&name));
    }

    pub(crate) fn is(&self, folder: &Path) -> bool {
        folder.file_name() == Some(OsStr::new(&self.name))
    }

    /// Called when Chromium has started.
    pub(crate) fn watch(&self) {
        self.keep();
        let name = CefString::from(LAST_USED);
        let watch = preference_manager_get_global().and_then(|browser| {
            browser.add_preference_observer(Some(&name), Some(&mut Observer::new()))
        });
        self.watch.set(watch);
    }

    /// Chromium changes it whenever a window comes to the front.
    pub(crate) fn keep(&self) {
        if let Some(browser) = preference_manager_get_global()
            && privacy::read(&browser, LAST_USED) != self.name.as_str()
        {
            privacy::write(&browser, vec![(LAST_USED, self.name.as_str().into())]);
        }
    }
}

wrap_preference_observer! {
    struct Observer;

    impl PreferenceObserver {
        fn on_preference_changed(&self, _name: Option<&CefString>) {
            post(Job::KeepFirstProfile);
        }
    }
}
