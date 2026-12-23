//! What CEF does not tell about downloads.
//!
//! CEF neither says that Chromium holds a file back because it is dangerous nor has a way to accept it.
//! Chromium's own page for downloads can do both. It is open as long as a download needs it.

use std::rc::Rc;

use meow_core::{Danger, DownloadId, DownloadStatus, ProfileId};
use serde::Deserialize;
use serde_json::json;

use crate::{
    background_page::{self, Subject},
    profile::Profile,
    state::State,
};

/// The smallest file of the page that Chromium offers the interface to.
pub(crate) const PAGE: &str = "chrome://downloads/strings.m.js";
/// Sends the state of all downloads and every change of it.
pub(crate) const WATCH: &str = r#"
(async () => {
    const { browserProxyFactory } = await import("chrome://downloads/downloads.js");
    const { handler, callbackRouter } = browserProxyFactory.getInstance();
    const send = (items) => meowReport(JSON.stringify(items.map((item) => ({
        id: Number(item.id),
        state: item.state,
        danger: item.dangerType,
    }))));
    callbackRouter.insertItems.addListener((index, items) => send(items));
    callbackRouter.updateItem.addListener((index, item) => send([item]));
    globalThis.meowDownloads = handler;
    handler.getDownloads([]);
})()"#;

/// A download as the page knows it.
#[derive(Clone, Copy, Deserialize)]
pub(crate) struct Found {
    id: u32,
    /// The number of `State` in Chromium's `downloads.mojom`, and below the one of `DangerType`.
    state: u32,
    danger: u32,
}

const IN_PROGRESS: u32 = 0;
const DANGEROUS: u32 = 4;
const INSECURE: u32 = 6;

impl Found {
    /// None if CEF reports the state as well, and with more details.
    fn status(self) -> Option<DownloadStatus> {
        match (self.state, self.danger) {
            // Accepted, but not complete yet.
            (IN_PROGRESS, _) => Some(DownloadStatus::Running),
            (INSECURE, _) => Some(DownloadStatus::Dangerous(Danger::Insecure)),
            // Only the type is known to be dangerous, or few people load this file.
            (DANGEROUS, 1 | 5) => Some(DownloadStatus::Dangerous(Danger::FileType)),
            (DANGEROUS, _) => Some(DownloadStatus::Dangerous(Danger::Harmful)),
            _ => None,
        }
    }
}

impl State {
    pub(crate) fn downloads_found(&self, profile: ProfileId, all: Vec<Found>) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        for found in all {
            let id = DownloadId(found.id);
            let is_changed = {
                let mut downloads = profile.downloads.borrow_mut();
                let known = downloads
                    .known
                    .get_mut(&id)
                    .filter(|known| known.is_unfinished());
                known.is_some_and(|known| {
                    let before = known.report.status;
                    let is_running = found.status() == Some(DownloadStatus::Running);
                    // CEF knows better whether it is paused.
                    if !(is_running && before == DownloadStatus::Paused) {
                        known.report.status = found.status().unwrap_or(before);
                    }
                    known.report.status != before
                })
            };
            if is_changed {
                self.report_download(&profile, id);
            }
        }
    }
}

/// Opens or closes the page, depending on whether a download needs it now.
pub(super) fn update(profile: &Rc<Profile>) {
    if profile.downloads.borrow().needs_page() {
        background_page::open(profile, Subject::Downloads);
    } else {
        background_page::close(profile, Subject::Downloads);
    }
}

/// The user wants a file that Chromium holds back.
pub(super) fn accept(profile: &Profile, id: DownloadId) {
    let Some(browser) = background_page::browser(profile, Subject::Downloads) else {
        return;
    };
    // Chromium only accepts it right after the user did something in its page. They did, in ours.
    for kind in ["rawKeyDown", "keyUp"] {
        let key = json!({ "type": kind, "key": "Shift", "windowsVirtualKeyCode": 16 });
        background_page::ask(&browser, "Input.dispatchKeyEvent", &key);
    }
    let call = format!("meowDownloads.saveSuspiciousRequiringGesture('{}')", id.0);
    let parameters = json!({ "expression": call, "userGesture": true });
    background_page::ask(&browser, "Runtime.evaluate", &parameters);
}
