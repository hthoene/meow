//! Switches extensions on and off and removes them, which CEF has no interface for.

use std::rc::Rc;

use meow_core::{ExtensionId, ProfileEvent, ProfileId, WindowId};
use tracing::error;

use crate::{
    hidden_page::{Outcome, Purpose},
    profile::Profile,
    state::State,
};

/// The smallest file of the page that may do this.
pub(crate) const PAGE: &str = "chrome://extensions/strings.m.js";

/// Ends once the background worker runs, so that no later change meets it while it starts. Chromium would
/// never stop a worker whose extension is switched off in that moment, and keep its process for minutes.
/// A worker that fails never reports that it runs.
const ENABLE: &str = "(async () => {
    const { management, developerPrivate } = chrome;
    const isStarted = new Promise((resolve) => {
        developerPrivate.onItemStateChanged.addListener(({ item_id, event_type }) => {
            if (item_id === '$ID' && event_type === 'SERVICE_WORKER_STARTED') resolve();
        });
    });
    await management.setEnabled('$ID', true);
    const { views } = await developerPrivate.getExtensionInfo('$ID');
    const isStarting = ({ type, renderProcessId }) =>
        type === 'EXTENSION_SERVICE_WORKER_BACKGROUND' && renderProcessId < 0;
    if (views.some(isStarting)) {
        await Promise.race([isStarted, new Promise((resolve) => setTimeout(resolve, 10000))]);
    }
})()";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Enable,
    Disable,
    /// Chromium asks the user in this window to confirm it.
    Remove {
        asks_in: WindowId,
    },
}

impl Change {
    fn to_enabled(enabled: bool) -> Self {
        if enabled { Self::Enable } else { Self::Disable }
    }
}

/// Chromium builds the identifier from the letters a to p.
fn is_identifier(text: &str) -> bool {
    text.len() == 32 && text.bytes().all(|byte| matches!(byte, b'a'..=b'p'))
}

pub(crate) fn script(extension: &ExtensionId, change: Change) -> String {
    let id = &extension.0;
    match change {
        Change::Enable => ENABLE.replace("$ID", id),
        Change::Disable => format!("chrome.management.setEnabled('{id}', false)"),
        Change::Remove { .. } => format!("chrome.management.uninstall('{id}')"),
    }
}

impl State {
    pub(crate) fn set_extension_enabled(
        &self,
        profile: ProfileId,
        extension: &ExtensionId,
        enabled: bool,
    ) {
        self.change_extension(profile, extension, Change::to_enabled(enabled));
    }

    /// Chromium asks the user in this window.
    pub(crate) fn remove_extension(&self, window: WindowId, extension: &ExtensionId) {
        if let Some(known) = self.window(window) {
            let change = Change::Remove { asks_in: window };
            self.change_extension(known.profile.id, extension, change);
        }
    }

    fn change_extension(&self, profile: ProfileId, extension: &ExtensionId, change: Change) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        if is_identifier(&extension.0) {
            let purpose = Purpose::ChangeExtension(extension.clone(), change);
            self.call_from_page(&profile, &purpose);
        } else {
            error!("an extension without a valid identifier cannot be changed");
            let event = ProfileEvent::ExtensionChangeFailed(extension.clone());
            self.emit_for_profile(profile.id, event);
        }
    }

    pub(crate) fn report_change(
        &self,
        profile: &Rc<Profile>,
        extension: &ExtensionId,
        change: Change,
        outcome: &Outcome,
    ) {
        if matches!(outcome, Outcome::Failed) {
            error!(?change, "an extension could not be changed");
            let event = ProfileEvent::ExtensionChangeFailed(extension.clone());
            self.emit_for_profile(profile.id, event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_identifiers_of_chromium_reach_the_page() {
        assert!(is_identifier(&"abcdefghijklmnop".repeat(2)));
        for invalid in ["", "abc", "'); alert('", &"q".repeat(32), &"A".repeat(32)] {
            assert!(!is_identifier(invalid), "{invalid}");
        }
    }
}
