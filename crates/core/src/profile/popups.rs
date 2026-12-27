//! What opens below the buttons of the interface. There is one at a time in each window.

use meow_ui_protocol::{Anchor, ExtensionId, Menu, ShownMenu, UiEvent};

use super::Profile;
use crate::{
    ModulePlace, WindowId,
    engine::Engine,
    window::{MenuTopic, StepDirection},
};

impl<E: Engine> Profile<E> {
    pub(super) fn open_menu(
        &mut self,
        id: WindowId,
        menu: Menu,
        topic: Option<MenuTopic>,
        anchor: Anchor,
    ) {
        self.replace_popup(id, topic);
        self.engine().open_menu(id, menu, anchor);
    }

    pub(super) fn open_extension_popup(
        &mut self,
        id: WindowId,
        extension: &ExtensionId,
        anchor: Anchor,
    ) {
        self.replace_popup(id, None);
        self.engine().open_extension_popup(id, extension, anchor);
    }

    /// Something else takes the place of a menu or of the panel of a module.
    pub(super) fn replace_popup(&mut self, id: WindowId, topic: Option<MenuTopic>) {
        self.data.modules.forget_surface(ModulePlace::Panel(id));
        if let Some(window) = self.window_mut(id) {
            window.menu = topic;
        }
    }

    pub(super) fn close_menu(&mut self, id: WindowId) {
        let window = self.window_mut(id);
        if window.is_some_and(|window| window.menu.take().is_some()) {
            self.engine().close_popup(id);
        }
    }

    /// Tells the interface which of its buttons has its menu open.
    pub(super) fn change_popup(&mut self, id: WindowId, is_open: bool) {
        let now = self.now();
        let Some(window) = self.window_mut(id) else {
            return;
        };
        if let Some(MenuTopic::Question(card)) = &mut window.menu {
            if is_open {
                card.shown_at.get_or_insert(now);
            } else if card.shown_at.is_some() {
                window.menu = None;
            }
        }
        let menu = match &window.menu {
            Some(MenuTopic::Main) if is_open => Some(ShownMenu::Main),
            Some(MenuTopic::Steps(StepDirection::Back)) if is_open => Some(ShownMenu::Back),
            Some(MenuTopic::Steps(StepDirection::Forward)) if is_open => Some(ShownMenu::Forward),
            Some(MenuTopic::Zoom) if is_open => Some(ShownMenu::Zoom),
            Some(MenuTopic::Question(_)) if is_open => Some(ShownMenu::Question),
            Some(MenuTopic::Website) if is_open => Some(ShownMenu::Website),
            Some(MenuTopic::Accounts) if is_open => Some(ShownMenu::Accounts),
            Some(MenuTopic::Popups) if is_open => Some(ShownMenu::Popups),
            Some(MenuTopic::InstallApp) if is_open => Some(ShownMenu::InstallApp),
            Some(MenuTopic::TabList) if is_open => Some(ShownMenu::TabList),
            Some(MenuTopic::Bookmarks(topic)) if is_open => {
                Some(ShownMenu::Bookmarks { topic: *topic })
            }
            _ => None,
        };
        if window.shown_menu != menu {
            window.shown_menu = menu;
            self.emit(id, &UiEvent::MenuShown { menu });
        }
    }
}
