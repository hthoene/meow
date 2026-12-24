//! Ends the background workers of extensions that are switched off.
//!
//! The process of an extension holds a new worker back until it knows the extension. If that is switched
//! off in this moment, the worker waits for something that never comes. Chromium does not stop it, because
//! it only counts workers that have started, and gives up after five minutes. Until then the process of
//! the extension stays.

use std::rc::Rc;

use meow_core::{Extension, ProfileId};
use serde_json::{Value, json};

use crate::{profile::Profile, state::State, window::BrowserWindow};

impl State {
    /// `extensions` are all of the profile, as Chromium has just listed them.
    pub(crate) fn stop_leftover_workers(&self, profile: &Profile, extensions: &[Extension]) {
        let off = extensions.iter().filter(|known| !known.status.is_enabled);
        let off: Vec<_> = off.map(|extension| extension.id.0.as_str()).collect();
        // A new list is on its way if something changed since, maybe an extension is on again.
        if off.is_empty() || profile.extensions_expected.get() {
            return;
        }
        if let Some(window) = self.window_that_answers(profile.id) {
            window.stop_workers(&off);
        }
    }

    fn window_that_answers(&self, profile: ProfileId) -> Option<Rc<BrowserWindow>> {
        let mut windows = self.windows_of(profile).into_iter();
        windows.find(|window| window.interface().is_some())
    }
}

impl BrowserWindow {
    fn stop_workers(&self, extensions: &[&str]) -> Option<()> {
        // Without a name, the answer describes the interface itself.
        let own = self.request("Target.getTargetInfo", &json!({}), None)?;
        let context = own.pointer("/targetInfo/browserContextId")?;
        let targets = self.request("Target.getTargets", &json!({}), None)?;
        for worker in workers(&targets, context, extensions) {
            self.request("Target.closeTarget", &json!({ "targetId": worker }), None);
        }
        Some(())
    }
}

/// The names of the workers. Other profiles can have the same extensions, but not the same context.
fn workers<'a>(targets: &'a Value, context: &Value, extensions: &[&str]) -> Vec<&'a str> {
    let is_leftover = |target: &&Value| {
        let address = target.get("url").and_then(Value::as_str);
        let extension = address.and_then(|address| {
            address
                .strip_prefix("chrome-extension://")?
                .split('/')
                .next()
        });
        target
            .get("type")
            .is_some_and(|kind| kind == "service_worker")
            && target.get("browserContextId") == Some(context)
            && extension.is_some_and(|extension| extensions.contains(&extension))
    };
    let targets = targets.get("targetInfos").and_then(Value::as_array);
    let leftover = targets.into_iter().flatten().filter(is_leftover);
    leftover
        .filter_map(|target| target.get("targetId")?.as_str())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_workers_of_extensions_that_are_off_in_this_profile_end() {
        let target = |id: &str, kind: &str, context: &str, url: &str| json!({ "targetId": id, "type": kind, "browserContextId": context, "url": url });
        let targets = json!({ "targetInfos": [
            target("left", "service_worker", "own", "chrome-extension://off/background.js"),
            target("other profile", "service_worker", "other", "chrome-extension://off/background.js"),
            target("on", "service_worker", "own", "chrome-extension://on/background.js"),
            target("page", "page", "own", "chrome-extension://off/options.html"),
            target("website", "service_worker", "own", "https://off/background.js"),
        ] });
        assert_eq!(workers(&targets, &json!("own"), &["off"]), ["left"]);
    }
}
