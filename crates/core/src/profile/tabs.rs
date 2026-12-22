//! Opens, shows, moves and closes tabs.

use std::mem::take;

use meow_ui_protocol::{Tab, TabId, UiEvent};

use super::Profile;
use crate::{
    WindowId, address,
    engine::{Engine, Insets, TabChange},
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
        for (address, foreground) in waiting {
            self.open_tab_in(id, &address, None, foreground);
        }
    }

    pub(super) fn open_empty_tab(&mut self, window: WindowId) {
        self.open_new_tab_page(window);
        self.focus_address_bar(window);
    }

    pub(super) fn open_new_tab_page(&mut self, window: WindowId) {
        let address = self.data.settings.get().new_tab_address.clone();
        self.open_tab(window, &address, None);
    }

    pub(super) fn open_tab(&mut self, window: WindowId, address: &str, opener: Option<TabId>) {
        self.open_tab_in(window, address, opener, true);
    }

    pub(super) fn open_tab_in(
        &mut self,
        id: WindowId,
        address: &str,
        opener: Option<TabId>,
        foreground: bool,
    ) {
        let Some(window) = self.window_mut(id) else {
            return;
        };
        if !window.shown && window.tabs.active().is_some() {
            window.waiting.push((address.to_owned(), foreground));
            return;
        }
        let tab = self.engine().open_tab(id, address);
        self.add(id, tab, opener, foreground);
    }

    pub(super) fn add(
        &mut self,
        id: WindowId,
        tab: TabId,
        opener: Option<TabId>,
        foreground: bool,
    ) {
        let Some(window) = self.window_mut(id) else {
            return;
        };
        let index = window.tabs.insert(tab, opener);
        if let Some(opened) = window.tabs.get(tab).cloned() {
            self.tell_modules_opened(id, index, &opened);
            let index = u32::try_from(index).unwrap_or(u32::MAX);
            self.emit(id, &UiEvent::TabOpened { tab: opened, index });
        }
        if foreground {
            self.activate(tab);
        }
    }

    pub(super) fn activate(&mut self, tab: TabId) {
        if let Some(id) = self.window_of(tab)
            && let Some(window) = self.window_mut(id)
            && window.tabs.activate(tab)
        {
            window.closing = false;
            self.tell_modules_activated(id, tab);
            self.show_active(id);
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

    fn report_move(&self, window: WindowId, tab: TabId, index: usize) {
        self.tell_modules_moved(tab, index);
        let index = u32::try_from(index).unwrap_or(u32::MAX);
        self.emit(window, &UiEvent::TabMoved { id: tab, index });
    }

    fn show_active(&mut self, id: WindowId) {
        let Some(window) = self.window(id) else {
            return;
        };
        let is_shown = window.shown;
        let Some(tab) = window.tabs.active() else {
            return;
        };
        self.emit(id, &UiEvent::TabActivated { id: tab });
        self.update_module_buttons(id);
        if is_shown {
            self.engine().show_tab(tab);
        }
    }

    pub(super) fn close(&mut self, tab: TabId) {
        let Some(id) = self.window_of(tab) else {
            return;
        };
        let Some(window) = self.window_mut(id) else {
            return;
        };
        let was_active = window.tabs.active() == Some(tab);
        window.tabs.remove(tab);
        let (is_empty, closing) = (window.tabs.all().is_empty(), window.closing);
        self.warnings.forget(tab);
        self.tell_modules_closed(id, tab, closing);
        self.emit(id, &UiEvent::TabClosed { id: tab });
        if is_empty {
            if closing || self.data.settings.get().close_window_with_last_tab {
                self.close_window(id);
            } else {
                self.open_empty_tab(id);
            }
        } else if was_active {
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
        change(tab);
        if *tab != before {
            let tab = tab.clone();
            self.tell_modules_updated(&before, &tab);
            self.emit(window, &UiEvent::TabUpdated { tab });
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
        let known = self.window(window);
        let tab = known.and_then(|window| window.tabs.get(tab));
        if tab.is_some_and(|tab| tab.url.is_empty()) {
            self.focus_address_bar(window);
        }
    }

    pub(super) fn focus_address_bar(&self, window: WindowId) {
        self.engine().focus_interface(window);
        self.emit(window, &UiEvent::FocusAddressBar);
    }
}
