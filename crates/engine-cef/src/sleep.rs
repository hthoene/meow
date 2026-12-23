//! Ends the pages of tabs that nobody looks at, which frees their memory.
//!
//! Chromium can do that itself. The tab keeps its history, its scroll position and its identity for
//! extensions, and Chromium loads the page again once its window appears. CEF has no interface for it.

use cef::CommandLine;
use meow_core::{TabEvent, TabId};
use serde_json::{Value, json};
use tracing::warn;

use crate::{
    hidden_page::{Outcome, Purpose},
    privacy, protocol,
    state::State,
};

/// The smallest file of a page that may do this.
pub(crate) const PAGE: &str = "chrome://bookmarks/strings.m.js";
/// Without this, Chromium replaces the whole tab by a new one, and CEF takes it for closed.
const KEEPS_TABS_FEATURE: &str = "WebContentsDiscard";

pub(crate) fn configure(command_line: &CommandLine) {
    privacy::extend(command_line, "enable-features", &[KEEPS_TABS_FEATURE]);
}

impl State {
    /// All tabs that the core names in a row share one page.
    pub(crate) fn sleep_tab(&self, tab: TabId) {
        let Some(window) = self.window_of(tab) else {
            return;
        };
        let purpose = Purpose::Sleep(vec![tab]);
        let is_added = self.extend_call(&window.profile, &purpose, |open| {
            if let Purpose::Sleep(tabs) = open {
                tabs.push(tab);
            }
        });
        if !is_added {
            self.call_from_page(&window.profile, &purpose);
        }
    }

    /// The result of the script tells for each of the tabs whether it sleeps now.
    pub(crate) fn sleep_script(&self, tabs: &[TabId]) -> String {
        let hidden = |tab: &TabId| Some(*tab).filter(|tab| !self.is_shown(*tab));
        let windows = tabs.iter().map(|tab| self.extension_window(hidden(tab)?));
        let windows: Value = windows.collect::<Vec<_>>().into();
        format!(
            "Promise.all({windows}.map(async (windowId) => {{
              try {{
                if (windowId === null) return false;
                const [tab] = await chrome.tabs.query({{ windowId }});
                await chrome.tabs.discard(tab.id);
                return true;
              }} catch {{
                return false;
              }}
            }}))"
        )
    }

    pub(crate) fn report_sleep(&self, tabs: &[TabId], outcome: &Outcome) {
        let Outcome::Done(Value::Array(asleep)) = outcome else {
            warn!("tabs could not be put to sleep");
            return;
        };
        for (tab, is_asleep) in tabs.iter().zip(asleep) {
            if *is_asleep == Value::Bool(true) {
                self.dismiss_dialogs(*tab);
                self.emit_for_tab(*tab, TabEvent::FellAsleep);
            }
        }
    }

    fn is_shown(&self, tab: TabId) -> bool {
        let window = self.window_of(tab);
        window.is_some_and(|window| window.active.get() == Some(tab))
    }

    /// The number by which extensions know the window of the tab, which holds no other one.
    pub(crate) fn extension_window(&self, id: TabId) -> Option<i64> {
        let known = {
            let tabs = self.tabs.borrow();
            tabs.iter().find(|tab| tab.id == id)?.extension_window
        };
        if known.is_some() {
            return known;
        }
        let browser = self.tab_browser(id)?;
        let window = "Browser.getWindowForTarget";
        let answer = protocol::request(&browser, window, &json!({}), None)?;
        let number = answer.get("windowId")?.as_i64()?;
        let mut tabs = self.tabs.borrow_mut();
        tabs.iter_mut().find(|tab| tab.id == id)?.extension_window = Some(number);
        Some(number)
    }
}
