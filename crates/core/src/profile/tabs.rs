//! Opens, shows, moves and closes tabs.

use std::mem::take;

use meow_ui_protocol::{TabId, UiEvent};

use super::Profile;
use crate::{
    WindowId,
    engine::{Engine, Insets},
    route::Route,
    tabs::{OpenTab, Place},
};

impl<E: Engine> Profile<E> {
    /// The first height arrives once the interface is drawn, so the window never flashes empty.
    pub(super) fn resize_bars(&mut self, id: WindowId, height: f64, left: f64, right: f64) {
        self.engine().set_page_insets(
            id,
            Insets {
                top: height,
                left,
                right,
                bottom: 0.0,
            },
        );
        let Some(window) = self.window_mut(id).filter(|window| !window.shown) else {
            return;
        };
        window.shown = true;
        let active = window.tabs.active();
        let waiting = take(&mut window.waiting);
        self.engine().show_window(id);
        self.data.modules.start_others();
        if let Some(active) = active {
            self.engine().show_tab(active);
            self.focus_address_bar_if_empty(id, active);
        } else {
            // The page that opened the window has gone before it could appear.
            self.open_new_tab_page(id);
        }
        for (tab, foreground) in waiting {
            if foreground {
                self.activate(tab);
            } else {
                self.load(tab);
            }
        }
        if !self.is_app_window(id) {
            self.continue_restoring(id);
        }
        self.load_pinned_tabs_soon();
    }

    pub(super) fn open_empty_tab(&mut self, window: WindowId) {
        self.open_new_tab_page(window);
        self.focus_address_bar(window);
    }

    pub(super) fn open_new_tab_page(&mut self, window: WindowId) {
        let address = self.data.settings.get().new_tab_address.clone();
        self.open_tab(window, &address, Place::End, true);
    }

    /// Opens an address in a new tab. Its page waits until the window is shown, unless it is the
    /// first one.
    pub(super) fn open_tab(
        &mut self,
        id: WindowId,
        address: &str,
        place: Place,
        foreground: bool,
    ) -> TabId {
        let tab = self.engine().next_tab_id();
        let opened = self.describe_new_tab(tab, address).not_loaded();
        let window = self.window_mut(id);
        let has_to_wait = window.filter(|window| !window.shown && window.tabs.active().is_some());
        let is_waiting = has_to_wait.is_some();
        if let Some(window) = has_to_wait {
            window.waiting.push((tab, foreground));
        }
        self.add(id, opened, place, foreground && !is_waiting);
        if !is_waiting {
            self.load(tab);
        }
        tab
    }

    pub(super) fn describe_new_tab(&mut self, id: TabId, address: &str) -> OpenTab {
        // The interface expects no address for an empty tab.
        let address = Some(address).filter(|address| !self.is_empty_page(address));
        OpenTab::new(id, address.unwrap_or_default(), self.next_key(), self.now())
    }

    pub(super) fn next_key(&mut self) -> u64 {
        // Unique even if the file with the open tabs is lost.
        self.last_key = (self.last_key + 1).max(self.now().0);
        self.last_key
    }

    pub(super) fn add(&mut self, id: WindowId, tab: OpenTab, place: Place, foreground: bool) {
        let opened = tab.id();
        self.put(id, tab, place);
        self.arrange(id);
        if foreground {
            self.activate(opened);
        }
    }

    /// Adds a tab without moving it to the others of its website.
    pub(super) fn put(&mut self, id: WindowId, tab: OpenTab, place: Place) {
        let Some(window) = self.window_mut(id) else {
            return;
        };
        let index = window.tabs.insert(tab.clone(), place);
        self.tell_modules_opened(id, index, &tab);
        self.emit(
            id,
            &UiEvent::TabOpened {
                tab: tab.shown,
                index: position(index),
            },
        );
        self.remember_tabs();
    }

    pub(super) fn activate(&mut self, tab: TabId) {
        let now = self.now();
        if let Some(id) = self.window_of(tab)
            && let Some(window) = self.window_mut(id)
            && window.tabs.activate(tab, now)
        {
            self.keep_window(id);
            self.show_active(id);
        }
    }

    /// Loads the page of a tab that sleeps.
    pub(super) fn load(&mut self, tab: TabId) {
        if self.is_asleep(tab) {
            if self.is_in_engine(tab) {
                self.engine().reload(tab);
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
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        tab.is_in_engine = true;
        let address = Some(tab.shown.url.clone()).filter(|address| !address.is_empty());
        let address = address.as_deref().unwrap_or(empty_page);
        self.engine().open_tab(id, window, address);
    }

    /// The page of a tab loads again.
    pub(super) fn wake(&mut self, tab: TabId) {
        self.update_tab(tab, |tab| tab.asleep = false);
    }

    pub(super) fn navigate(&mut self, tab: TabId, address: &str) {
        if let Some(window) = self.window_of(tab) {
            self.keep_window(window);
        }
        if self.is_in_engine(tab) {
            self.engine().navigate(tab, address);
        } else {
            if let Some(sleeping) = self.tab_mut(tab) {
                sleeping.route = Route::new(address);
            }
            self.update_tab(tab, |tab| address.clone_into(&mut tab.url));
            self.follow_website(tab);
        }
    }

    pub(super) fn reload(&mut self, tab: TabId) {
        if self.is_asleep(tab) {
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

    pub(super) fn duplicate(&mut self, tab: TabId) {
        if let Some(window) = self.window_of(tab)
            && let Some(original) = self.tab(tab)
        {
            let address = original.shown.url.clone();
            if address.is_empty() {
                self.open_empty_tab(window);
            } else {
                self.open_tab(window, &address, Place::After(tab), true);
            }
        }
    }

    pub(super) fn pin(&mut self, tab: TabId, pinned: bool) {
        let Some(id) = self.window_of(tab) else {
            return;
        };
        let Some(before) = self.tab(tab).cloned() else {
            return;
        };
        let window = self.window_mut(id);
        if let Some(index) = window.and_then(|window| window.tabs.pin(tab, pinned)) {
            self.report_update(id, &before);
            self.report_move(id, tab, index);
            self.arrange(id);
            if pinned {
                self.leave_alone(tab);
            }
        }
    }

    pub(super) fn move_before(&mut self, tab: TabId, before: Option<TabId>) {
        if let Some(id) = self.window_of(tab)
            && let Some(window) = self.window_mut(id)
            && let Some(index) = window.tabs.move_before(tab, before)
        {
            self.report_move(id, tab, index);
        }
    }

    pub(super) fn move_active(&mut self, id: WindowId, offset: isize) {
        let window = self.window_mut(id);
        if let Some((tab, index)) = window.and_then(|window| window.tabs.move_active(offset)) {
            self.report_move(id, tab, index);
        }
    }

    fn report_move(&mut self, window: WindowId, tab: TabId, index: usize) {
        self.tell_modules_moved(tab, index);
        let index = position(index);
        self.emit(window, &UiEvent::TabMoved { id: tab, index });
        self.remember_tabs();
    }

    pub(super) fn show_active(&mut self, id: WindowId) {
        let tabs = self.window(id).map(|window| &window.tabs);
        let Some(shown) = tabs.and_then(|tabs| tabs.get(tabs.active()?)) else {
            return;
        };
        let (tab, at) = (shown.id(), shown.shown.last_used);
        self.close_old_card(id);
        self.tell_modules_activated(id, tab);
        if self.is_in_engine(tab) {
            // The engine loads the page of a tab that it shows.
            self.wake(tab);
        } else {
            self.load(tab);
        }
        self.emit(id, &UiEvent::TabActivated { id: tab, at });
        self.update_module_buttons(id);
        self.update_page_saved(id);
        if self.window(id).is_some_and(|window| window.shown) {
            self.engine().show_tab(tab);
        }
        self.remember_tabs();
    }

    /// Closes a tab unless its page asks the user to stay and they do.
    pub(super) fn close_tab(&mut self, tab: TabId) {
        if self.leave_anyway(tab) {
            return;
        }
        if let Some(window) = self.window_of(tab) {
            self.keep_window(window);
        }
        if self.is_in_engine(tab) {
            self.engine().close_tab(tab);
        } else {
            self.close(tab);
        }
    }

    /// Closes the tabs of the window that are behind the first `skipped` ones, except for `kept` and
    /// pinned ones.
    fn close_tabs(&mut self, window: WindowId, kept: TabId, skipped: usize) {
        let Some(tabs) = self.window(window).map(|window| &window.tabs) else {
            return;
        };
        let closable = tabs.all().iter().skip(skipped);
        let closable = closable.filter(|tab| tab.id() != kept && !tab.shown.pinned);
        let closable: Vec<_> = closable.map(OpenTab::id).collect();
        // Otherwise the neighbours would load one after the other, only to close as well.
        if tabs.active().is_some_and(|tab| closable.contains(&tab)) {
            self.activate(kept);
        }
        for tab in closable {
            self.close_tab(tab);
        }
    }

    pub(super) fn close_others(&mut self, tab: TabId) {
        if let Some(window) = self.window_of(tab) {
            self.close_tabs(window, tab, 0);
        }
    }

    pub(super) fn close_after(&mut self, tab: TabId) {
        if let Some(id) = self.window_of(tab)
            && let Some(index) = self.window(id).and_then(|window| window.tabs.index_of(tab))
        {
            self.close_tabs(id, tab, index + 1);
        }
    }

    /// The tab is gone.
    pub(super) fn close(&mut self, tab: TabId) {
        let Some(id) = self.window_of(tab) else {
            return;
        };
        let Some(window) = self.window_mut(id) else {
            return;
        };
        let was_active = window.tabs.active() == Some(tab);
        // The window of an app has nothing else to show.
        let is_closing = window.closing.is_some() || window.app.is_some();
        let removed = window.tabs.remove(tab);
        let is_gone = |tab: &OpenTab| is_closing && !tab.is_in_engine;
        let is_empty = window.tabs.all().iter().all(is_gone);
        let group = removed
            .as_ref()
            .and_then(|(_, tab)| tab.shown.group.as_ref());
        let is_single = group.is_some_and(|group| window.tabs.has_single(group));
        let removed = removed.filter(|_| !is_closing);
        let closed = removed.and_then(|(index, tab)| self.remember_closed(id, index, &tab));
        self.warnings.forget(tab);
        self.apps.offers.forget(tab);
        self.follow_visit(tab, None);
        self.stop_waiting_for(tab);
        self.tell_modules_closed(id, tab, is_closing);
        self.emit(id, &UiEvent::TabClosed { id: tab });
        self.count_closed(tab, closed);
        if is_single {
            self.arrange(id);
        }
        self.remember_tabs();
        if is_empty {
            let has_to_close = is_closing || self.data.settings.get().close_window_with_last_tab;
            if has_to_close && (is_closing || !self.asks_before_closing(id)) {
                self.close_window(id);
            } else {
                self.open_empty_tab(id);
            }
        } else if was_active && is_closing {
            // The next one must not load, because it closes as well.
            self.show_next_loaded(id);
        } else if was_active {
            self.show_active(id);
        }
    }

    /// For a tab that has nothing to show.
    pub(super) fn close_unless_last(&mut self, tab: TabId) {
        let window = self.window_of(tab).and_then(|window| self.window(window));
        if window.is_some_and(|window| window.tabs.all().len() > 1) {
            self.close_tab(tab);
        }
    }

    /// Only a page that asks the user to stay is left then.
    fn show_next_loaded(&mut self, id: WindowId) {
        let now = self.now();
        let Some(window) = self.window_mut(id) else {
            return;
        };
        let mut tabs = window.tabs.all().iter();
        let loaded = tabs.find(|tab| !tab.shown.asleep).map(OpenTab::id);
        if loaded.is_some_and(|tab| window.tabs.activate(tab, now)) {
            self.show_active(id);
        }
    }

    fn focus_address_bar_if_empty(&self, window: WindowId, tab: TabId) {
        if self.tab(tab).is_some_and(|tab| tab.shown.url.is_empty()) {
            self.focus_address_bar(window);
        }
    }
}

fn position(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}
