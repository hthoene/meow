//! Hides the pages of tabs that Meow opens in the background, so that Chromium slows them down.
//!
//! Chromium takes a new page for visible until its window appeared once, and CEF cannot create
//! hidden ones. Only the tabs that scripts open start correctly on their own.
//!
//! The protocol of the developer tools can hide a page. The interface sends the command, because CEF
//! never ends a connection to the page itself. Chromium would take that page for one under
//! inspection and neither report that it hangs nor free its memory.

use std::{cell::Cell, rc::Rc as Shared};

use cef::{
    Browser, DevToolsMessageObserver, ImplBrowser, ImplBrowserHost, ImplBrowserView,
    ImplDevToolsMessageObserver, ImplView, WrapDevToolsMessageObserver, rc::Rc,
    wrap_dev_tools_message_observer,
};
use meow_core::TabId;
use serde_json::{Value, json};
use tracing::warn;

use crate::{
    state::{Job, State, post},
    window::BrowserWindow,
};

const REQUEST_ID: i32 = 1;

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
            .filter_map(|tab| Some((Shared::clone(&tab.owner), tab.never_shown.take()?)))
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

    /// The main process answers these methods before the call returns.
    fn request(&self, method: &str, params: &Value, session: Option<&str>) -> Option<Value> {
        let host = self.interface_browser()?.host()?;
        let mut message = json!({ "id": REQUEST_ID, "method": method, "params": params });
        if let (Some(session), Some(message)) = (session, message.as_object_mut()) {
            message.insert("sessionId".to_owned(), session.into());
        }
        let answer = Shared::new(Cell::new(None));
        let mut observer = Answer::new(Shared::clone(&answer));
        let registration = host.add_dev_tools_message_observer(Some(&mut observer));
        host.send_dev_tools_message(Some(message.to_string().as_bytes()));
        drop(registration);
        answer.take()
    }

    fn interface_browser(&self) -> Option<Browser> {
        self.interface()?.as_browser_view()?.browser()
    }
}

wrap_dev_tools_message_observer! {
    struct Answer {
        result: Shared<Cell<Option<Value>>>,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_message(
            &self,
            _browser: Option<&mut Browser>,
            message: Option<&[u8]>,
        ) -> i32 {
            let message = message.and_then(|message| serde_json::from_slice(message).ok());
            let mut message: Value = message.unwrap_or_default();
            if message.get("id") == Some(&REQUEST_ID.into())
                && let Some(result) = message.get_mut("result")
            {
                self.result.set(Some(result.take()));
            }
            1
        }
    }
}
