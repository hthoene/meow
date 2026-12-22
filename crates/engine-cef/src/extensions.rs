//! Finds the installed extensions. CEF has no interface for them, but Chrome keeps the list in its
//! preferences and reports changes.

use std::{fs, path::Path, thread};

use cef::{
    CefString, ImplPreferenceManager, ImplPreferenceObserver, JsonWriterOptions,
    PreferenceObserver, Registration, WrapPreferenceObserver, rc::Rc,
    request_context_get_global_context, wrap_preference_observer, write_json,
};
use meow_core::{Extension, ExtensionId, ExtensionSource, ExtensionStatus};
use serde_json::{Map, Value};
use tracing::warn;

use crate::{
    icon, state,
    state::{Job, post, post_delayed},
};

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
pub(crate) fn watch() -> Option<Registration> {
    post(Job::FindExtensions);
    let name = CefString::from(PREFERENCE);
    request_context_get_global_context()?
        .add_preference_observer(Some(&name), Some(&mut Changed::new()))
}

wrap_preference_observer! {
    struct Changed;

    impl PreferenceObserver {
        fn on_preference_changed(&self, _name: Option<&CefString>) {
            let first = state::with(|state| state.expect_extensions());
            if first == Some(true) {
                post_delayed(Job::FindExtensions, SETTLE_MILLISECONDS);
            }
        }
    }
}

/// Reads the list and then the files of the extensions on another thread.
pub(crate) fn find(profile: &Path) {
    let Some(mut list) = request_context_get_global_context()
        .and_then(|context| context.preference(Some(&CefString::from(PREFERENCE))))
    else {
        return;
    };
    let list = write_json(Some(&mut list), JsonWriterOptions::default());
    let list = CefString::from(&list).to_string();
    let folder = profile.join("Default").join("Extensions");
    thread::spawn(move || {
        let entries: Map<String, Value> = serde_json::from_str(&list).unwrap_or_default();
        let extensions = entries
            .iter()
            .filter_map(|(id, entry)| {
                let folder = folder.join(entry.get("path")?.as_str()?);
                load(id, status(entry)?, &folder)
            })
            .collect();
        post(Job::ReportExtensions(extensions));
    });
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

fn load(id: &str, status: ExtensionStatus, folder: &Path) -> Option<Extension> {
    let read = |path: &str| fs::read(folder.join(path.trim_start_matches('/'))).ok();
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
