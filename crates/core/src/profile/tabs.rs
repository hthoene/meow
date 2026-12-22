//! Opens, shows, moves and closes tabs.

use std::mem::take;

use meow_ui_protocol::{Tab, TabId, UiEvent};

use super::Profile;
use crate::{
    WindowId, address,
    engine::{Engine, Insets, TabChange},
    tabs::{OpenTab, Place},
};

const EMPTY_PAGE: &str = "about:blank";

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
        }
        for (tab, foreground) in waiting {
            if foreground {
                self.activate(tab);
            } else {
                self.load(tab);
            }
        }
        self.continue_restoring(id);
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
        let mut opened = self.describe_new_tab(tab, address);
        opened.shown.asleep = true;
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
        let address = Some(address).filter(|address| *address != EMPTY_PAGE);
        OpenTab::new(id, address.unwrap_or_default(), self.next_key(), self.now())
    }

    pub(super) fn next_key(&mut self) -> u64 {
        // Unique even if the file with the open tabs is lost.
        self.last_key = (self.last_key + 1).max(self.now().0);
        self.last_key
    }

    pub(super) fn add(&mut self, id: WindowId, tab: OpenTab, place: Place, foreground: bool) {
        let Some(window) = self.window_mut(id) else {
            return;
        };
        let index = window.tabs.insert(tab.clone(), place);
        self.tell_modules_opened(id, index, &tab);
        let opened = tab.id();
        self.emit(
            id,
            &UiEvent::TabOpened {
                tab: tab.shown,
                index: position(index),
            },
        );
        self.remember_tabs();
        if foreground {
            self.activate(opened);
        }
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
        let Some(sleeping) = self.tab(tab).filter(|tab| tab.shown.asleep) else {
            return;
        };
        let address = Some(sleeping.shown.url.clone()).filter(|address| !address.is_empty());
        if let Some(window) = self.window_of(tab) {
            let address = address.as_deref().unwrap_or(EMPTY_PAGE);
            self.engine().open_tab(tab, window, address);
            self.update_tab(tab, |tab| tab.asleep = false);
        }
    }

    pub(super) fn navigate(&mut self, tab: TabId, address: &str) {
        if let Some(window) = self.window_of(tab) {
            self.keep_window(window);
        }
        if self.is_asleep(tab) {
            self.update_tab(tab, |tab| address.clone_into(&mut tab.url));
        } else {
            self.engine().navigate(tab, address);
        }
    }

    pub(super) fn reload(&mut self, tab: TabId) {
        if self.is_asleep(tab) {
            self.load(tab);
        } else {
            self.engine().reload(tab);
        }
    }

    fn is_asleep(&self, tab: TabId) -> bool {
        self.tab(tab).is_some_and(|tab| tab.shown.asleep)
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
        let Some(tab) = self.window(id).and_then(|window| window.tabs.active()) else {
            return;
        };
        self.tell_modules_activated(id, tab);
        self.load(tab);
        self.emit(id, &UiEvent::TabActivated { id: tab });
        self.update_module_buttons(id);
        if self.window(id).is_some_and(|window| window.shown) {
            self.engine().show_tab(tab);
        }
        self.remember_tabs();
    }

    /// Closes a tab unless its page asks the user to stay and they do.
    pub(super) fn close_tab(&mut self, tab: TabId) {
        if let Some(window) = self.window_of(tab) {
            self.keep_window(window);
        }
        if self.is_asleep(tab) {
            self.close(tab);
        } else {
            self.engine().close_tab(tab);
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
        let is_closing = window.closing.is_some();
        let removed = window.tabs.remove(tab);
        // The engine does not know those that sleep.
        let is_gone = |tab: &OpenTab| is_closing && tab.shown.asleep;
        let is_empty = window.tabs.all().iter().all(is_gone);
        if let Some((index, removed)) = removed.filter(|_| !is_closing) {
            self.remember_closed(id, index, &removed);
        }
        self.warnings.forget(tab);
        self.tell_modules_closed(id, tab, is_closing);
        self.emit(id, &UiEvent::TabClosed { id: tab });
        self.remember_tabs();
        if is_empty {
            if is_closing || self.data.settings.get().close_window_with_last_tab {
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

    pub(super) fn update_tab(&mut self, id: TabId, change: impl FnOnce(&mut Tab)) {
        let Some(window) = self.window_of(id) else {
            return;
        };
        let known = self.window_mut(window);
        let Some(tab) = known.and_then(|window| window.tabs.get_mut(id)) else {
            return;
        };
        let before = tab.clone();
        change(&mut tab.shown);
        self.report_update(window, &before);
    }

    /// Reports what is different from `before`.
    fn report_update(&mut self, window: WindowId, before: &OpenTab) {
        let Some(tab) = self.tab(before.id()) else {
            return;
        };
        let (old, new) = (&before.shown, &tab.shown);
        if old == new {
            return;
        }
        // Many pages change their title all the time, for example to count messages.
        let is_worth_keeping = old.url != new.url
            || old.pinned != new.pinned
            || old.title.is_empty() != new.title.is_empty()
            || old.icon.is_none() != new.icon.is_none();
        let tab = tab.clone();
        self.tell_modules_updated(before, &tab);
        self.emit(window, &UiEvent::TabUpdated { tab: tab.shown });
        if is_worth_keeping {
            self.remember_tabs();
        }
    }

    pub(super) fn change_tab(&mut self, id: TabId, change: TabChange) {
        // The interface expects no title and address for an empty tab.
        self.update_tab(id, |tab| match change {
            TabChange::Title(_) if tab.url.is_empty() => tab.title.clear(),
            TabChange::Title(title) => tab.title = title,
            TabChange::Address(address) => {
                // Pages without an icon never report that. Within a site the icon mostly stays.
                if address::site(&tab.url) != address::site(&address) {
                    tab.icon = None;
                }
                tab.url = address;
                if tab.url == EMPTY_PAGE {
                    tab.url.clear();
                }
            }
            TabChange::Icon(icon) => tab.icon = icon,
            TabChange::Loading {
                loading,
                can_go_back,
                can_go_forward,
            } => {
                tab.loading = loading;
                tab.can_go_back = can_go_back;
                tab.can_go_forward = can_go_forward;
            }
        });
    }

    fn focus_address_bar_if_empty(&self, window: WindowId, tab: TabId) {
        if self.tab(tab).is_some_and(|tab| tab.shown.url.is_empty()) {
            self.focus_address_bar(window);
        }
    }

    pub(super) fn focus_address_bar(&self, window: WindowId) {
        self.engine().focus_interface(window);
        self.emit(window, &UiEvent::FocusAddressBar);
    }
}

fn position(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}
