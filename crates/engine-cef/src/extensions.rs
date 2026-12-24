//! Finds the installed extensions. CEF has no interface for them, but Chrome keeps the list in its
//! preferences and reports changes.

use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

use cef::{
    CefString, ImplPreferenceManager, ImplPreferenceObserver, JsonWriterOptions,
    PreferenceObserver, Registration, WrapPreferenceObserver, rc::Rc, wrap_preference_observer,
    write_json,
};
use meow_core::{
    Extension, ExtensionId, ExtensionSource, ExtensionStatus, ProfileEvent, ProfileId,
};
use meow_files::Files;
use serde_json::{Map, Value};
use tracing::warn;

use crate::{
    icon,
    profile::Profile,
    state::{self, Job, State, post, post_delayed},
};

/// Chrome opens its windows for an installed extension within this time.
const INSTALLATION: Duration = Duration::from_secs(5);
const PREFERENCE: &str = "extensions.settings";
/// Chrome changes the preference several times in a row, for example during an installation.
const SETTLE_MILLISECONDS: i64 = 200;
/// Parts of Chrome itself, see `ManifestLocation` in Chromium.
const BUILT_IN_LOCATIONS: [u64; 2] = [5, 10];
/// Added by other programs: through a file, the registry of Windows, or one of them with an address
/// to download it from. Extensions of an administrator have other numbers.
const EXTERNAL_LOCATIONS: [u64; 3] = [2, 3, 6];
/// Chromium waits for the user, see `DisableReason` there.
const WAITS_FOR_USER: u64 = 1 << 13;

/// Reports the extensions now and after every change, for as long as the result exists.
pub(crate) fn watch(profile: &Profile) -> Option<Registration> {
    post(Job::FindExtensions(profile.id));
    let name = CefString::from(PREFERENCE);
    let mut observer = Changed::new(profile.id);
    let context = profile.context();
    context.add_preference_observer(Some(&name), Some(&mut observer))
}

/// Whether the last change is so recent that windows of Chrome probably belong to it.
pub(crate) fn has_just_changed(profile: &Profile) -> bool {
    let changed = profile.extensions_changed.get();
    changed.is_some_and(|changed| changed.elapsed() <= INSTALLATION)
}

wrap_preference_observer! {
    struct Changed {
        profile: ProfileId,
    }

    impl PreferenceObserver {
        fn on_preference_changed(&self, _name: Option<&CefString>) {
            let profile = state::with(|state| state.profile(self.profile)).flatten();
            let Some(profile) = profile else { return };
            profile.extensions_changed.set(Some(Instant::now()));
            if !profile.extensions_expected.replace(true) {
                post_delayed(Job::FindExtensions(self.profile), SETTLE_MILLISECONDS);
            }
        }
    }
}

/// Reads the list and then the files of the extensions on another thread.
pub(crate) fn find(profile: &Profile) {
    profile.extensions_expected.set(false);
    let list = profile
        .context()
        .preference(Some(&CefString::from(PREFERENCE)));
    let (Some(mut list), Some(folders)) = (list, &profile.folders) else {
        return;
    };
    let list = write_json(Some(&mut list), JsonWriterOptions::default());
    let list = CefString::from(&list).to_string();
    let (id, files) = (profile.id, folders.files.folder("Extensions"));
    thread::spawn(move || {
        let entries: Map<String, Value> = serde_json::from_str(&list).unwrap_or_default();
        let extensions = entries
            .iter()
            .filter_map(|(id, entry)| {
                let path = Path::new(entry.get("path")?.as_str()?);
                let folder = if path.is_absolute() {
                    // The user has loaded it from there.
                    Files::readable(path.to_owned())
                } else {
                    files.folder(path)
                };
                load(id, status(entry)?, &folder)
            })
            .collect();
        post(Job::ReportExtensions(id, extensions));
    });
}

impl State {
    pub(crate) fn report_extensions(&self, id: ProfileId, extensions: &[Extension]) {
        if let Some(profile) = self.profile(id) {
            self.stop_leftover_workers(&profile, extensions);
        }
        let event = ProfileEvent::ExtensionsChanged(extensions.to_vec());
        self.emit_for_profile(id, event);
    }
}

/// Reads an entry of Chrome's list. Returns none for parts of Chrome itself.
fn status(entry: &Value) -> Option<ExtensionStatus> {
    let location = entry.get("location").and_then(Value::as_u64);
    if location.is_some_and(|place| BUILT_IN_LOCATIONS.contains(&place)) {
        return None;
    }
    // Older versions of Chrome add the reasons up to one number.
    let reasons: Vec<u64> = match entry.get("disable_reasons") {
        Some(Value::Array(reasons)) => reasons.iter().filter_map(Value::as_u64).collect(),
        Some(reasons) => reasons
            .as_u64()
            .filter(|sum| *sum != 0)
            .into_iter()
            .collect(),
        None => Vec::new(),
    };
    let source = if location.is_some_and(|place| EXTERNAL_LOCATIONS.contains(&place)) {
        // Chromium also sets this after it gave up asking, but then the reason stays.
        let is_acknowledged = entry.get("ack_external") == Some(&Value::Bool(true));
        let waits = reasons.iter().any(|reason| reason & WAITS_FOR_USER != 0);
        ExtensionSource::Program {
            is_confirmed: is_acknowledged && !waits,
        }
    } else {
        ExtensionSource::User
    };
    Some(ExtensionStatus {
        is_enabled: reasons.is_empty(),
        source,
    })
}

fn load(id: &str, status: ExtensionStatus, folder: &Files) -> Option<Extension> {
    let read = |path: &str| folder.read(path.trim_start_matches('/')).ok();
    let id = ExtensionId(id.to_owned());
    let address = |path: &str, content: &[u8]| icon::data_address(mime_type(path), content);
    let extension = Extension::from_manifest(id, status, &read("manifest.json")?, read, address);
    extension
        .inspect_err(|cause| warn!(%cause, "ignored an extension"))
        .ok()
}

fn mime_type(path: &str) -> &'static str {
    let extension = Path::new(path).extension().and_then(|name| name.to_str());
    match extension.unwrap_or_default() {
        "svg" => "image/svg+xml",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "image/png",
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn is_enabled(entry: &Value) -> bool {
        status(entry).unwrap().is_enabled
    }

    #[test]
    fn disabled_extensions_are_recognized_and_built_in_ones_left_out() {
        assert!(is_enabled(&json!({"location": 1})));
        assert!(is_enabled(&json!({"location": 4, "disable_reasons": []})));
        assert!(!is_enabled(&json!({"location": 1, "disable_reasons": [1]})));
        assert!(!is_enabled(&json!({"location": 1, "disable_reasons": 1})));
        assert!(status(&json!({"location": 5})).is_none());
    }

    #[test]
    fn extensions_of_other_programs_count_as_confirmed_once_the_user_switched_them_on() {
        let source = |entry: Value| status(&entry).unwrap().source;
        let program = |is_confirmed| ExtensionSource::Program { is_confirmed };
        assert_eq!(source(json!({"location": 1})), ExtensionSource::User);
        assert_eq!(source(json!({"location": 6})), program(false));
        let waiting = json!({"location": 3, "disable_reasons": [8192], "ack_external": true});
        assert_eq!(source(waiting), program(false));
        let used = json!({"location": 3, "disable_reasons": [], "ack_external": true});
        assert_eq!(source(used), program(true));
        let switched_off = json!({"location": 3, "disable_reasons": [1], "ack_external": true});
        assert_eq!(source(switched_off), program(true));
    }
}
