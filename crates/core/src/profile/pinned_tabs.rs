//! Loads pinned tabs of the last time by themselves, so that mail and chat pages notify the user again.

use std::time::Duration;

use meow_ui_protocol::TabId;

use super::Profile;
use crate::{
    WindowId,
    engine::{Engine, Reminder},
    tabs::OpenTab,
};

/// More pages at once would slow down the one that the user looks at.
const PAGES_AT_ONCE: usize = 2;
/// How long others wait for a page.
const PATIENCE: Duration = Duration::from_secs(10);

/// The visible page is mostly drawn only after it has loaded.
const PAUSE: Duration = Duration::from_millis(500);

/// The pages that load after the start.
#[derive(Default)]
pub(super) struct PinnedTabs {
    /// Visible tabs that the pinned ones wait for.
    visible: Vec<TabId>,
    waiting: Vec<TabId>,
    loading: Vec<TabId>,
}

/// Returns whether the tab was among them.
fn remove(tabs: &mut Vec<TabId>, tab: TabId) -> bool {
    let count = tabs.len();
    tabs.retain(|known| *known != tab);
    tabs.len() < count
}

impl<E: Engine> Profile<E> {
    /// The pinned tabs of a window that returned load once its visible page is there.
    pub(super) fn expect_pinned_tabs(&mut self, id: WindowId) {
        let Some(window) = self.window(id) else {
            return;
        };
        let visible = window.tabs.active();
        let tabs = window.tabs.all().iter();
        let pinned = tabs.filter(|tab| tab.shown.pinned && !tab.is_in_engine);
        let pinned: Vec<_> = pinned.map(OpenTab::id).collect();
        self.pinned_tabs.waiting.extend(pinned);
        if let Some(visible) = visible {
            self.pinned_tabs.visible.push(visible);
            self.limit_loading(visible);
        }
    }

    fn limit_loading(&self, tab: TabId) {
        let reminder = Reminder::LoadsTooLong(tab);
        self.engine().remind(self.id(), reminder, PATIENCE);
    }

    /// The page of a tab is there, gone or takes too long.
    pub(super) fn stop_waiting_for(&mut self, tab: TabId) {
        if remove(&mut self.pinned_tabs.visible, tab) {
            self.load_pinned_tabs_soon();
        }
        if remove(&mut self.pinned_tabs.loading, tab) {
            self.load_pinned_tabs();
        }
    }

    pub(super) fn load_pinned_tabs_soon(&self) {
        let pinned = &self.pinned_tabs;
        if pinned.visible.is_empty() && !pinned.waiting.is_empty() {
            self.engine()
                .remind(self.id(), Reminder::LoadPinnedTabs, PAUSE);
        }
    }

    pub(super) fn load_pinned_tabs(&mut self) {
        if self.is_deleted || !self.data.settings.get().tabs.load_pinned {
            self.pinned_tabs.waiting.clear();
        }
        while self.pinned_tabs.visible.is_empty()
            && self.pinned_tabs.loading.len() < PAGES_AT_ONCE
            && let Some(tab) = self.take_pinned_tab()
        {
            self.pinned_tabs.loading.push(tab);
            self.limit_loading(tab);
            self.load(tab);
        }
    }

    /// The next one whose window is there to stay.
    fn take_pinned_tab(&mut self) -> Option<TabId> {
        let position = self.pinned_tabs.waiting.iter().position(|&id| {
            let window = self.window_of(id).and_then(|window| self.window(window));
            let is_open = window.is_some_and(|window| window.shown && window.closing.is_none());
            let tab = self.tab(id);
            let is_waiting = |tab: &OpenTab| tab.shown.pinned && !tab.is_in_engine;
            // Only the user can take the place of another account.
            is_open && tab.is_some_and(is_waiting) && !self.is_paused(id)
        })?;
        Some(self.pinned_tabs.waiting.remove(position))
    }
}
