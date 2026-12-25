//! Loads the pages of tabs.

use meow_ui_protocol::{PageAction, TabId};

use super::Profile;
use crate::{engine::Engine, route::Route};

impl<E: Engine> Profile<E> {
    /// Loads the page of a tab that sleeps.
    pub(super) fn load(&mut self, tab: TabId) {
        if self.is_asleep(tab) {
            if self.is_in_engine(tab) {
                self.engine().reload(tab);
            } else if self.waits_for_account(tab) {
                return;
            } else {
                self.open_in_engine(tab);
            }
            self.wake(tab);
        }
    }

    fn open_in_engine(&mut self, id: TabId) {
        let Some(window) = self.window_of(id) else {
            return;
        };
        let empty_page = self.empty_page();
        let storage = self.storage_of(id);
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        tab.is_in_engine = true;
        let address = Some(tab.shown.url.clone()).filter(|address| !address.is_empty());
        let address = address.as_deref().unwrap_or(empty_page);
        let is_muted = tab.shown.media.muted;
        self.engine().open_tab(id, window, address, storage);
        if is_muted {
            let action = PageAction::Mute { muted: true };
            self.engine().control_page(id, action);
        }
    }

    /// The page of a tab loads again.
    pub(super) fn wake(&mut self, tab: TabId) {
        self.update_tab(tab, |tab| tab.asleep = false);
    }

    pub(super) fn navigate(&mut self, tab: TabId, address: &str) {
        if let Some(window) = self.window_of(tab) {
            self.keep_window(window);
        }
        if self.leave_account(tab, address) {
            return;
        }
        if self.is_in_engine(tab) {
            self.engine().navigate(tab, address);
        } else {
            if let Some(sleeping) = self.tab_mut(tab) {
                sleeping.route = Route::new(address);
            }
            self.update_tab(tab, |tab| address.clone_into(&mut tab.url));
            self.follow_website(tab);
            if self.is_paused(tab) {
                self.activate_paused(tab);
            }
        }
    }

    pub(super) fn reload(&mut self, tab: TabId) {
        if self.is_paused(tab) {
            self.activate_paused(tab);
        } else if self.is_asleep(tab) {
            self.load(tab);
        } else {
            self.engine().reload(tab);
        }
    }

    pub(super) fn is_asleep(&self, tab: TabId) -> bool {
        self.tab(tab).is_some_and(|tab| tab.shown.asleep)
    }

    pub(super) fn is_in_engine(&self, tab: TabId) -> bool {
        self.tab(tab).is_some_and(|tab| tab.is_in_engine)
    }
}
