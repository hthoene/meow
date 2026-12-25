//! Keeps the browsers of closed tabs while they still download something.
//!
//! CEF ends everything a browser loads when it closes, also its downloads. A closed tab therefore only
//! disappears at first, together with its window if that closed as well.

use std::rc::Rc;

use cef::{Browser, CefString, ImplBrowser, ImplBrowserView, ImplFrame, ImplWindow};
use meow_core::{ProfileId, Storage, TabEvent, TabId, WindowId};

use super::text;
use crate::{
    profile::Profile,
    state::{Job, State, close_browser, post},
    tab::{EMPTY_PAGE, End, Tab},
    window::BrowserWindow,
};

impl State {
    /// Called when a tab should close. Returns whether its browser has to stay for now.
    pub(crate) fn keep_tab(&self, id: TabId, force: bool) -> bool {
        let Some(browser) = self.tab_browser(id) else {
            return false;
        };
        if !self.is_downloading(&browser) {
            return false;
        }
        let page = browser.main_frame();
        let page = page.filter(|page| !force && !text(&page.url()).is_empty());
        if let Some(page) = page {
            if let Some(tab) = self.tabs.borrow_mut().iter_mut().find(|tab| tab.id == id) {
                tab.end = Some(End::LeavePage);
            }
            // The page may ask the user to stay, as if the tab really closed.
            page.load_url(Some(&CefString::from(EMPTY_PAGE)));
        } else {
            self.hide_closed_tab(id);
        }
        true
    }

    /// Another page has replaced the one in the tab. The core must hear of its end first, because it
    /// remembers the address of a closed tab.
    pub(crate) fn leave_closed_tab(&self, id: TabId, address: &str) {
        let is_leaving = {
            let mut tabs = self.tabs.borrow_mut();
            let tab = tabs.iter_mut().find(|tab| tab.id == id);
            tab.is_some_and(|tab| tab.end.take_if(|end| *end == End::LeavePage).is_some())
        };
        if is_leaving && address == EMPTY_PAGE {
            self.hide_closed_tab(id);
        }
    }

    fn hide_closed_tab(&self, id: TabId) {
        let Some(tab) = self.remove_tab(id) else {
            return;
        };
        let (window, profile) = (tab.window.clone(), tab.owner.profile.id);
        self.kept_tabs.borrow_mut().push(tab);
        if let Some(window) = window {
            window.hide();
        }
        self.emit_for_tab(id, TabEvent::Closed);
        post(Job::ReleaseTabs(profile));
    }

    /// Instead of closing a window without tabs. Returns whether it has to stay for now.
    pub(crate) fn keep_window(&self, window: &BrowserWindow) -> bool {
        let is_needed = self.owns_kept_tab(window.id);
        if is_needed {
            if let Some(native) = window.native() {
                native.hide();
            }
            self.forget_window(window.id);
        }
        is_needed
    }

    fn owns_kept_tab(&self, window: WindowId) -> bool {
        let tabs = self.kept_tabs.borrow();
        tabs.iter().any(|tab| tab.owner.id == window)
    }

    /// Closes the browsers that have nothing left to do.
    pub(crate) fn release_tabs(&self, profile: ProfileId) {
        for browser in self.kept_browsers(profile) {
            if !self.is_downloading(&browser) {
                close_browser(&browser, true);
            }
        }
    }

    pub(crate) fn kept_browsers(&self, profile: ProfileId) -> Vec<Browser> {
        let tabs = self.kept_tabs.borrow();
        let own = tabs.iter().filter(|tab| tab.owner.profile.id == profile);
        own.filter_map(|tab| tab.view.browser()).collect()
    }

    pub(crate) fn kept_browsers_in(&self, profile: &Profile, storage: Storage) -> Vec<Browser> {
        let tabs = self.kept_tabs.borrow();
        let own = tabs
            .iter()
            .filter(|tab| tab.owner.profile.id == profile.id && tab.storage == storage);
        own.filter_map(|tab| tab.view.browser()).collect()
    }

    /// The browser of a kept tab has closed. Returns none if the tab is not one of them.
    pub(crate) fn forget_kept_tab(&self, id: TabId) -> Option<Tab> {
        let tab = {
            let mut tabs = self.kept_tabs.borrow_mut();
            let position = tabs.iter().position(|tab| tab.id == id)?;
            tabs.remove(position)
        };
        let owner = Rc::clone(&tab.owner);
        if self.window(owner.id).is_none()
            && !self.owns_kept_tab(owner.id)
            && let Some(window) = owner.native()
        {
            window.close();
        }
        Some(tab)
    }
}
