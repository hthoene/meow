//! What a tab shows if its page does not load, or not safely.

use meow_ui_protocol::{ErrorPage, TabId};
use tracing::error;

use super::Profile;
use crate::{
    engine::{Engine, PageFailure},
    tabs::OpenTab,
    website::host_of,
};

impl<E: Engine> Profile<E> {
    pub(super) fn show_error(&mut self, id: TabId, failure: PageFailure) {
        if let Some(tab) = self.tab_mut(id) {
            tab.failure = Some(failure);
        }
        if let Some(tab) = self.tab(id) {
            self.show_failure(tab);
        }
    }

    pub(super) fn forget_failure(&mut self, id: TabId) {
        if let Some(tab) = self.tab_mut(id) {
            tab.failure = None;
        }
    }

    /// The colours or the language changed.
    pub(super) fn renew_error_pages(&self) {
        let tabs = self.windows.iter().flat_map(|window| window.tabs.all());
        for tab in tabs {
            self.show_failure(tab);
        }
    }

    fn show_failure(&self, tab: &OpenTab) {
        let Some(failure) = &tab.failure else { return };
        let address = &tab.shown.url;
        let is_website = address.starts_with("https://") || address.starts_with("http://");
        let page = ErrorPage {
            appearance: self.data.settings.get().appearance.clone(),
            website: if is_website {
                host_of(address).to_owned()
            } else {
                address.clone()
            },
            title: failure.title.clone(),
            problem: failure.problem,
            code: failure.code.clone(),
        };
        match serde_json::to_string(&page) {
            Ok(page) => self.engine().show_error_page(tab.id(), &page),
            Err(cause) => error!(%cause, "cannot describe why a page failed"),
        }
    }

    /// Leads back to the previous page if that is safe, or else away from the tab.
    pub(super) fn leave_page(&mut self, id: TabId, may_go_back: bool) {
        let window = self.window_of(id).and_then(|window| self.window(window));
        let Some(window) = window else { return };
        let tab = window.tabs.get(id);
        if may_go_back && tab.is_some_and(|tab| tab.shown.can_go_back) {
            self.engine().go_back(id);
        } else if window.tabs.all().len() > 1 || window.app.is_some() {
            self.close_tab(id);
        } else {
            let address = &self.data.settings.get().new_tab_address;
            self.engine().navigate(id, address);
        }
    }
}
