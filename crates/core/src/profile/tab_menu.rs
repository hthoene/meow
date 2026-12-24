//! The menus of the tab bar.

use meow_ui_protocol::{Anchor, Menu, TabId, TabMenu, TabMenuContent, TabMenuTopic, UiEvent};

use super::{Profile, tabs::position};
use crate::{WindowId, engine::Engine, window::MenuTopic};

impl<E: Engine> Profile<E> {
    pub(super) fn open_tab_menu(&mut self, id: WindowId, topic: TabMenuTopic, anchor: Anchor) {
        self.open_menu(id, Menu::Tabs, Some(MenuTopic::Tabs(topic)), anchor);
    }

    /// The user chose a tab in the bar.
    pub(super) fn activate_from_bar(&mut self, window: WindowId, tab: TabId) {
        self.close_menu(window);
        self.activate(tab);
    }

    /// Answers the page of the menu. With a topic, it moves on to that one.
    pub(super) fn describe_tab_menu(&mut self, id: WindowId, topic: Option<TabMenuTopic>) {
        let Some(window) = self.window_mut(id) else {
            return;
        };
        if let Some(topic) = topic {
            window.menu = Some(MenuTopic::Tabs(topic));
        }
        let Some(MenuTopic::Tabs(topic)) = window.menu.clone() else {
            return;
        };
        let Some(content) = self.menu_content(id, &topic) else {
            self.engine().close_popup(id);
            return;
        };
        let menu = TabMenu {
            appearance: self.data.settings.get().appearance.clone(),
            content,
        };
        self.emit(id, &UiEvent::TabMenu { menu: menu.into() });
    }

    /// None if the topic is gone.
    fn menu_content(&self, window: WindowId, topic: &TabMenuTopic) -> Option<TabMenuContent> {
        let can_reopen = !self.memory.closed.is_empty();
        Some(match topic {
            TabMenuTopic::Tab { id } => {
                let tabs = &self.window(window)?.tabs;
                let index = tabs.index_of(*id)?;
                let mut others = tabs.all().iter().filter(|tab| tab.id() != *id);
                let mut next = tabs.all().iter().skip(index + 1);
                TabMenuContent::Tab {
                    id: *id,
                    pinned: tabs.get(*id)?.shown.pinned,
                    has_others: others.any(|tab| !tab.shown.pinned),
                    has_next: next.any(|tab| !tab.shown.pinned),
                    transfer: self.describe_transfer(window),
                    can_reopen,
                }
            }
            TabMenuTopic::Windows { id } => {
                self.window(window)?.tabs.get(*id)?;
                TabMenuContent::Windows {
                    id: *id,
                    can_leave: self.has_several_tabs(window),
                    windows: self.other_windows(window),
                }
            }
            TabMenuTopic::Bar => TabMenuContent::Bar {
                can_reopen,
                other_windows: position(self.mergeable_windows(window).len()),
            },
            TabMenuTopic::Merge => TabMenuContent::Merge {
                windows: self.mergeable_windows(window),
            },
            TabMenuTopic::RecentlyClosed => TabMenuContent::RecentlyClosed {
                tabs: self.memory.closed.describe(),
            },
        })
    }
}
