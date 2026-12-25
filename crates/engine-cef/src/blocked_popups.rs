//! Windows that pages want to open on their own. Chromium would hold them back without telling Meow, so
//! `app` switches that off and this takes its place.

use cef::{Browser, CefString, Frame, ImplBrowser, ImplBrowserHost, ImplFrame};
use meow_core::{BlockedPopup, PageAddress, PagePlace, PopupId, TabEvent, TabId};
use serde_json::json;

use crate::{
    client::Role, interface, page_scheme, site_permissions, state::State, tab::EMPTY_PAGE,
};

/// A page that tries it again and again would otherwise fill the memory.
const MOST: usize = 25;
/// Pages of Meow, add-ons and Chromium.
const TRUSTED: [&str; 3] = ["chrome-extension://", "chrome://", "devtools://"];

struct Known {
    id: PopupId,
    address: String,
    /// Its name for the page, which can show several pages in the same window.
    name: String,
    /// The identifier of the frame that wanted to open it.
    frame: String,
}

/// The blocked windows of a tab.
#[derive(Default)]
pub(crate) struct BlockedPopups {
    known: Vec<Known>,
    /// The user wants to see this one, and the page is about to open it.
    opening: Option<String>,
}

impl BlockedPopups {
    /// Whether the user wants this one now.
    fn take_wanted(&mut self, address: &str) -> bool {
        self.opening.take_if(|wanted| *wanted == address).is_some()
    }

    /// Returns whether it is a new one.
    fn add(&mut self, new: Known) -> bool {
        let is_new = self.known.iter().all(|known| known.address != new.address);
        let is_added = is_new && self.known.len() < MOST;
        if is_added {
            self.known.push(new);
        }
        is_added
    }

    fn take(&mut self, id: PopupId) -> Option<Known> {
        let position = self.known.iter().position(|known| known.id == id)?;
        Some(self.known.remove(position))
    }
}

fn is_trusted(page: &str) -> bool {
    interface::is_own_address(page) || TRUSTED.iter().any(|scheme| page.starts_with(scheme))
}

impl State {
    /// Whether a window that a page opens without a click must not appear.
    pub(crate) fn blocks_popup(
        &self,
        role: Role,
        browser: &Browser,
        frame: Option<&Frame>,
        address: &str,
        name: String,
    ) -> bool {
        let page = frame.map_or_default(page_scheme::main_frame_address);
        if is_trusted(&page) {
            return false;
        }
        let address = if address.is_empty() {
            EMPTY_PAGE
        } else {
            address
        };
        if let Role::Tab(tab) = role
            && self.with_popups(tab, |popups| popups.take_wanted(address)) == Some(true)
        {
            return false;
        }
        let context = browser.host().and_then(|host| host.request_context());
        if context.is_some_and(|context| site_permissions::may_open_windows(&context, &page)) {
            return false;
        }
        if let Role::Tab(tab) = role {
            let frame = frame.map(|frame| CefString::from(&frame.identifier()).to_string());
            self.keep_popup(tab, address.to_owned(), name, frame.unwrap_or_default());
        }
        true
    }

    fn keep_popup(&self, tab: TabId, address: String, name: String, frame: String) {
        let id = PopupId(self.last_popup.get() + 1);
        self.last_popup.set(id.0);
        let new = Known {
            id,
            address: address.clone(),
            name,
            frame,
        };
        if self.with_popups(tab, |popups| popups.add(new)) == Some(true) {
            let popup = BlockedPopup {
                id,
                address: PageAddress(address),
            };
            self.emit_for_tab(tab, TabEvent::PopupBlocked(popup));
        }
    }

    pub(crate) fn open_blocked_popup(&self, tab: TabId, id: PopupId) {
        let popup = self.with_popups(tab, |popups| popups.take(id)).flatten();
        let (Some(popup), Some(browser)) = (popup, self.tab_browser(tab)) else {
            return;
        };
        let frame = CefString::from(&*popup.frame);
        if let Some(frame) = browser.frame_by_identifier(Some(&frame)) {
            // Only the page itself can open a window that stays connected to it, which logins need.
            let script = format!(
                "void window.open({}, {})",
                json!(popup.address),
                json!(popup.name)
            );
            self.with_popups(tab, |popups| popups.opening = Some(popup.address));
            frame.execute_java_script(Some(&CefString::from(&*script)), None, 0);
        } else {
            let place = PagePlace::Tab { foreground: true };
            self.request_page(Role::Tab(tab), &browser, popup.address, place);
        }
    }

    /// Another page took the place of the one that wanted to open them.
    pub(crate) fn forget_popups(&self, tab: TabId) {
        self.with_popups(tab, |popups| *popups = BlockedPopups::default());
    }

    fn with_popups<T>(
        &self,
        tab: TabId,
        action: impl FnOnce(&mut BlockedPopups) -> T,
    ) -> Option<T> {
        let mut tabs = self.tabs.borrow_mut();
        let tab = tabs.iter_mut().find(|known| known.id == tab)?;
        Some(action(&mut tab.popups))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn popup(id: u32, address: &str) -> Known {
        Known {
            id: PopupId(id),
            address: address.to_owned(),
            name: String::new(),
            frame: String::new(),
        }
    }

    #[test]
    fn a_page_cannot_fill_the_list() {
        let mut popups = BlockedPopups::default();
        assert!(popups.add(popup(1, "https://a.example/")));
        assert!(!popups.add(popup(2, "https://a.example/")));
        for id in 3..100 {
            popups.add(popup(id, &format!("https://a.example/{id}")));
        }
        assert_eq!(popups.known.len(), MOST);
    }

    #[test]
    fn only_the_wanted_window_opens_and_only_once() {
        let mut popups = BlockedPopups {
            opening: Some("https://a.example/".to_owned()),
            ..BlockedPopups::default()
        };
        assert!(!popups.take_wanted("https://b.example/"));
        assert!(popups.take_wanted("https://a.example/"));
        assert!(!popups.take_wanted("https://a.example/"));
    }

    #[test]
    fn only_own_pages_and_add_ons_open_windows_freely() {
        assert!(is_trusted("meow://settings/"));
        assert!(is_trusted("chrome-extension://abc/a.html"));
        for page in [
            "https://chrome.example/",
            "file:///a.html",
            "about:blank",
            "",
        ] {
            assert!(!is_trusted(page), "{page}");
        }
    }
}
