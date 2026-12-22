//! Finds the installed extensions. CEF has no interface for them, but Chrome keeps the list in its
//! preferences and reports changes.

use std::{fs, path::Path, thread};

use cef::{
    CefString, ImplPreferenceManager, ImplPreferenceObserver, JsonWriterOptions,
    PreferenceObserver, Registration, WrapPreferenceObserver, rc::Rc,
    request_context_get_global_context, wrap_preference_observer, write_json,
};
use meow_core::{Extension, ExtensionId};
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
            .filter(|(_, entry)| is_active(entry))
            .filter_map(|(id, entry)| load(id, &folder.join(entry.get("path")?.as_str()?)))
            .collect();
        post(Job::ReportExtensions(extensions));
    });
}

fn is_active(entry: &Value) -> bool {
    let number = |name: &str| entry.get(name).and_then(Value::as_u64);
    let built_in = number("location").is_some_and(|place| BUILT_IN_LOCATIONS.contains(&place));
    let disabled = entry
        .get("disable_reasons")
        .is_some_and(|reasons| match reasons {
            Value::Array(reasons) => !reasons.is_empty(),
            reasons => reasons.as_u64() != Some(0),
        });
    !built_in && !disabled
}

fn load(id: &str, folder: &Path) -> Option<Extension> {
    let read = |path: &str| fs::read(folder.join(path.trim_start_matches('/'))).ok();
    let id = ExtensionId(id.to_owned());
    let address = |path: &str, content: &[u8]| icon::data_address(mime_type(path), content);
    let extension = Extension::from_manifest(id, &read("manifest.json")?, read, address);
    extension.unwrap_or_else(|cause| {
        warn!(%cause, "ignored an extension");
        None
    })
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

    use super::is_active;

    #[test]
    fn disabled_and_built_in_extensions_are_left_out() {
        assert!(is_active(&json!({"location": 1})));
        assert!(is_active(&json!({"location": 4, "disable_reasons": []})));
        assert!(!is_active(&json!({"location": 1, "disable_reasons": [1]})));
        assert!(!is_active(&json!({"location": 1, "disable_reasons": 1})));
        assert!(!is_active(&json!({"location": 5})));
    }
}
