//! Hides the pages of tabs that Meow opens in the background, so that Chromium slows them down.
//!
//! Chromium takes a new page for visible until its window appeared once, and CEF cannot create
//! hidden ones. Only the tabs that scripts open start correctly on their own.
//!
//! The protocol of the developer tools can hide a page. The interface sends the command, because CEF
//! never ends a connection to the page itself. Chromium would take that page for one under
//! inspection and neither report that it hangs nor free its memory.

use std::rc::Rc;

use cef::{Browser, ImplBrowserView, ImplView};
use meow_core::TabId;
use serde_json::{Value, json};
use tracing::warn;

use crate::{
    protocol,
    state::{Job, State, post},
    window::BrowserWindow,
};

impl State {
    /// Remembers the page of a new tab, the only one that is not among the pages from `before`.
    pub(crate) fn expect_background(&self, id: TabId, window: &BrowserWindow, before: &[String]) {
        let mut new = window.pages();
        new.retain(|page| !before.contains(page));
        let mut tabs = self.tabs.borrow_mut();
        let tab = tabs.iter_mut().find(|tab| tab.id == id);
        let Some(tab) = tab.filter(|_| new.len() == 1) else {
            warn!("a tab in the background is not slowed down");
            return;
        };
        tab.never_shown = new.pop();
        // The core shows the tab right after this if it opens in the foreground.
        post(Job::HideBackground);
    }

    /// The page becomes visible on its own once its window appears.
    pub(crate) fn forget_background(&self, shown: TabId) {
        let mut tabs = self.tabs.borrow_mut();
        if let Some(tab) = tabs.iter_mut().find(|tab| tab.id == shown) {
            tab.never_shown = None;
        }
        if tabs.iter().any(|tab| tab.never_shown.is_some()) {
            post(Job::HideBackground);
        }
    }

    /// Until the first tab of a window is shown, it is open which one that will be.
    pub(crate) fn hide_background(&self) {
        let pages: Vec<_> = self
            .tabs
            .borrow_mut()
            .iter_mut()
            .filter(|tab| {
                tab.owner
                    .active
                    .get()
                    .is_some_and(|active| active != tab.id)
            })
            .filter_map(|tab| Some((Rc::clone(&tab.owner), tab.never_shown.take()?)))
            .collect();
        for (window, page) in pages {
            if window.hide_page(&page).is_none() {
                warn!("a tab in the background is not slowed down");
            }
        }
    }
}

impl BrowserWindow {
    /// The names that the protocol gives to all open pages.
    pub(crate) fn pages(&self) -> Vec<String> {
        let targets = self.request("Target.getTargets", &json!({}), None);
        let targets = targets
            .as_ref()
            .and_then(|result| result.get("targetInfos")?.as_array());
        targets
            .into_iter()
            .flatten()
            .filter(|target| target.get("type").is_some_and(|kind| kind == "page"))
            .filter_map(|target| target.get("targetId")?.as_str().map(str::to_owned))
            .collect()
    }

    fn hide_page(&self, page: &str) -> Option<()> {
        let attach = json!({ "targetId": page, "flatten": true });
        let attached = self.request("Target.attachToTarget", &attach, None)?;
        let session = attached.get("sessionId")?.as_str()?;
        // Freezing also hides the page. It stays hidden when it goes on, which it needs for loading.
        let states = ["frozen", "active"].map(|state| {
            let state = json!({ "state": state });
            self.request("Page.setWebLifecycleState", &state, Some(session))
        });
        self.request(
            "Target.detachFromTarget",
            &json!({ "sessionId": session }),
            None,
        )?;
        states.iter().all(Option::is_some).then_some(())
    }

    pub(crate) fn request(
        &self,
        method: &str,
        params: &Value,
        session: Option<&str>,
    ) -> Option<Value> {
        protocol::request(&self.interface_browser()?, method, params, session)
    }

    fn interface_browser(&self) -> Option<Browser> {
        self.interface()?.as_browser_view()?.browser()
    }
}
