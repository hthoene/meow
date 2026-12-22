//! Tabs that pages open on their own. CEF announces them and then creates the view.

use std::rc::Rc;

use meow_core::{NewTab, TabId};

use super::State;
use crate::window::BrowserWindow;

pub(crate) struct ExpectedTab {
    popup_id: i32,
    pub(crate) opener: TabId,
    pub(crate) owner: Rc<BrowserWindow>,
    pub(crate) tab: NewTab,
}

impl State {
    pub(crate) fn next_tab_id(&self) -> TabId {
        let id = self.last_tab_id.get() + 1;
        self.last_tab_id.set(id);
        TabId(id)
    }

    pub(crate) fn expect_tab(
        &self,
        popup_id: i32,
        opener: TabId,
        foreground: bool,
    ) -> Option<TabId> {
        let owner = self.window_of(opener)?;
        let id = self.next_tab_id();
        self.expected_tabs.borrow_mut().push(ExpectedTab {
            popup_id,
            opener,
            owner,
            tab: NewTab { id, foreground },
        });
        Some(id)
    }

    pub(crate) fn forget_expected_tab(&self, popup_id: i32) {
        self.expected_tabs
            .borrow_mut()
            .retain(|expected| expected.popup_id != popup_id);
    }

    /// The tab for the view that CEF just created. It does so right after the announcement, or
    /// reports that it will not.
    pub(crate) fn take_expected_tab(&self) -> Option<ExpectedTab> {
        self.expected_tabs.borrow_mut().pop()
    }
}
