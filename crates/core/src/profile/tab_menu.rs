//! The menus of the tab bar.

use meow_ui_protocol::{Anchor, Menu, TabMenu, TabMenuContent, TabMenuTopic, UiCommand, UiEvent};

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
                let is_closable = |position: usize| {
                    let tab = tabs.all().get(position);
                    position != index && tab.is_some_and(|tab| !tab.shown.pinned)
                };
                TabMenuContent::Tab {
                    id: *id,
                    pinned: tabs.get(*id)?.shown.pinned,
                    has_others: (0..tabs.all().len()).any(is_closable),
                    has_next: (index + 1..tabs.all().len()).any(is_closable),
                    can_reopen,
                }
            }
            TabMenuTopic::Bar => TabMenuContent::Bar { can_reopen },
            TabMenuTopic::RecentlyClosed => TabMenuContent::RecentlyClosed {
                tabs: self.memory.closed.describe(),
            },
        })
    }
}
