//! What CEF does not tell about downloads.
//!
//! CEF neither says that Chromium holds a file back because it is dangerous nor has a way to accept it.
//! Chromium's own page for downloads can do both. It loads in a window that never appears, as long as
//! a download needs it.

use std::rc::Rc;

use cef::{
    Browser, BrowserView, DevToolsMessageObserver, ImplBrowser, ImplBrowserHost,
    ImplDevToolsMessageObserver, ImplPanel, ImplPanelDelegate, ImplViewDelegate, ImplWindow,
    ImplWindowDelegate, Rect, Registration, RuntimeStyle, View, Window, WindowDelegate,
    WrapDevToolsMessageObserver, WrapWindowDelegate, rc::Rc as _, window_create_top_level,
    wrap_dev_tools_message_observer, wrap_window_delegate,
};
use meow_core::{Danger, DownloadId, DownloadStatus, ProfileId};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    client::Role,
    profile::Profile,
    state::{self, Job, State, post},
    tab,
};

/// The smallest file of the page that Chromium offers the interface to.
const PAGE: &str = "chrome://downloads/strings.m.js";
const BINDING: &str = "meowReceiveDownloads";
/// Sends the state of all downloads and every change of it.
const WATCH: &str = r#"
(async () => {
    const { browserProxyFactory } = await import("chrome://downloads/downloads.js");
    const { handler, callbackRouter } = browserProxyFactory.getInstance();
    const send = (items) => meowReceiveDownloads(JSON.stringify(items.map((item) => ({
        id: Number(item.id),
        state: item.state,
        danger: item.dangerType,
    }))));
    callbackRouter.insertItems.addListener((index, items) => send(items));
    callbackRouter.updateItem.addListener((index, item) => send([item]));
    globalThis.meowDownloads = handler;
    handler.getDownloads([]);
})()"#;
/// Nobody ever sees it.
const HIDDEN: Rect = Rect {
    x: 0,
    y: 0,
    width: 320,
    height: 240,
};

pub(super) struct Page {
    window: Option<Window>,
    browser: Option<Browser>,
    /// CEF reports to the observer as long as this exists.
    registration: Option<Registration>,
}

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
    /// The page is loaded.
    pub(crate) fn watch_downloads(&self, profile: ProfileId, browser: &Browser) {
        let (Some(profile), Some(host)) = (self.profile(profile), browser.host()) else {
            return;
        };
        let registration =
            host.add_dev_tools_message_observer(Some(&mut Messages::new(profile.id)));
        if let Some(page) = &mut profile.downloads.borrow_mut().page {
            page.browser = Some(browser.clone());
            page.registration = registration;
        }
        ask(browser, "Runtime.enable", &json!({}));
        ask(browser, "Runtime.addBinding", &json!({ "name": BINDING }));
        ask(browser, "Runtime.evaluate", &json!({ "expression": WATCH }));
    }

    pub(crate) fn downloads_found(&self, profile: ProfileId, all: &[Found]) {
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
    let (is_open, is_needed) = {
        let downloads = profile.downloads.borrow();
        (downloads.page.is_some(), downloads.needs_page())
    };
    if is_open && !is_needed {
        close(profile);
    } else if is_needed && !is_open {
        let role = Role::DownloadPage(profile.id);
        let Some(view) = tab::create_view(profile, role, PAGE, RuntimeStyle::CHROME) else {
            return;
        };
        profile.downloads.borrow_mut().page = Some(Page {
            window: None,
            browser: None,
            registration: None,
        });
        window_create_top_level(Some(&mut PageWindow::new(profile.id, view)));
    }
}

/// The user wants a file that Chromium holds back.
pub(super) fn accept(profile: &Profile, id: DownloadId) {
    let browser = {
        let downloads = profile.downloads.borrow();
        downloads
            .page
            .as_ref()
            .and_then(|page| page.browser.clone())
    };
    let Some(browser) = browser else { return };
    // Chromium only accepts it right after the user did something in its page. They did, in ours.
    for kind in ["rawKeyDown", "keyUp"] {
        let key = json!({ "type": kind, "key": "Shift", "windowsVirtualKeyCode": 16 });
        ask(&browser, "Input.dispatchKeyEvent", &key);
    }
    let call = format!("meowDownloads.saveSuspiciousRequiringGesture('{}')", id.0);
    let parameters = json!({ "expression": call, "userGesture": true });
    ask(&browser, "Runtime.evaluate", &parameters);
}

pub(crate) fn close(profile: &Profile) {
    let page = profile.downloads.borrow_mut().page.take();
    if let Some(window) = page.and_then(|page| page.window) {
        window.close();
    }
}

fn ask(browser: &Browser, method: &str, parameters: &Value) {
    if let Some(host) = browser.host() {
        // Nobody waits for the answers.
        let message = json!({ "id": 1, "method": method, "params": parameters });
        host.send_dev_tools_message(Some(message.to_string().as_bytes()));
    }
}

wrap_dev_tools_message_observer! {
    struct Messages {
        profile: ProfileId,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_event(
            &self,
            _browser: Option<&mut Browser>,
            method: Option<&cef::CefString>,
            parameters: Option<&[u8]>,
        ) {
            if method.is_none_or(|method| method.to_string() != "Runtime.bindingCalled") {
                return;
            }
            let parameters: Option<Value> =
                parameters.and_then(|text| serde_json::from_slice(text).ok());
            let payload = parameters.as_ref().and_then(|call| call["payload"].as_str());
            if let Some(found) = payload.and_then(|text| serde_json::from_str(text).ok()) {
                // The observer must not go away while it is called.
                post(Job::DownloadsFound(self.profile, found));
            }
        }
    }
}

wrap_window_delegate! {
    struct PageWindow {
        profile: ProfileId,
        view: BrowserView,
    }

    impl ViewDelegate {}

    impl PanelDelegate {}

    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle {
            // CEF blocks the page in its own style.
            RuntimeStyle::CHROME
        }

        fn is_frameless(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            HIDDEN
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            state::with(|state| {
                let profile = state.profile(self.profile)?;
                let mut downloads = profile.downloads.borrow_mut();
                downloads.page.as_mut()?.window = Some(window.clone());
                Some(())
            });
            window.set_to_fill_layout();
            window.add_child_view(Some(&mut View::from(&self.view)));
        }
    }
}
