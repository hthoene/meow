//! The menus of the tab bar.

use std::cmp::Reverse;

use meow_ui_protocol::{
    Anchor, EntryName, GatheredTab, Menu, PageAddress, TabId, TabMenu, TabMenuContent,
    TabMenuTopic, UiCommand, UiEvent,
};

use super::Profile;
use crate::{WindowId, engine::Engine};

impl<E: Engine> Profile<E> {
    pub(super) fn open_tab_menu(&mut self, id: WindowId, topic: TabMenuTopic, anchor: Anchor) {
        if let Some(window) = self.window_mut(id) {
            window.menu = Some(topic);
            let menu = Menu::Tabs;
            self.open_popup(id, UiCommand::OpenMenu { menu, anchor });
        }
    }

    pub(super) fn close_tab_menu(&mut self, id: WindowId) {
        let window = self.window_mut(id);
        if window.is_some_and(|window| window.menu.take().is_some()) {
            self.engine().close_popup(id);
        }
    }

    /// The user chose a tab in the bar or in the list of an entry.
    pub(super) fn activate_from_bar(&mut self, window: WindowId, tab: TabId) {
        self.close_tab_menu(window);
        self.activate(tab);
    }

    /// Answers the page of the menu. With a topic, it moves on to that one.
    pub(super) fn describe_tab_menu(&mut self, id: WindowId, topic: Option<TabMenuTopic>) {
        let Some(window) = self.window_mut(id) else {
            return;
        };
        if topic.is_some() {
            window.menu = topic;
        }
        let topic = window.menu.clone();
        let Some(content) = topic.and_then(|topic| self.menu_content(id, &topic)) else {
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
                    has_next: next.any(|tab| !tab.shown.pinned && tab.is_in_bar()),
                    can_reopen,
                }
            }
            TabMenuTopic::Bar => TabMenuContent::Bar { can_reopen },
            TabMenuTopic::RecentlyClosed => TabMenuContent::RecentlyClosed {
                tabs: self.memory.closed.describe(),
            },
            TabMenuTopic::Gathered { name } => TabMenuContent::Gathered {
                name: name.clone(),
                tabs: self.gathered_tabs(window, name)?,
            },
        })
    }

    /// None if the entry is gone.
    fn gathered_tabs(&self, window: WindowId, name: &EntryName) -> Option<Vec<GatheredTab>> {
        let tabs = self.window(window)?.tabs.all().iter();
        let mut tabs: Vec<_> = tabs
            .filter(|tab| tab.shown.gathered.as_ref() == Some(name))
            .collect();
        tabs.sort_by_key(|tab| Reverse(tab.last_used));
        let tabs = tabs.into_iter().map(|tab| GatheredTab {
            id: tab.id(),
            title: tab.shown.title.clone(),
            url: PageAddress(tab.shown.url.clone()),
        });
        let tabs: Vec<_> = tabs.collect();
        (!tabs.is_empty()).then_some(tabs)
    }
}
