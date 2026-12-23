//! What the keyboard shortcuts do.

use meow_ui_protocol::{BookmarkMenuTopic, Menu, TabId, UiEvent};

use super::Profile;
use crate::{Engine, WindowId, shortcut::Shortcut};

impl<E: Engine> Profile<E> {
    pub(super) fn shortcut(&mut self, id: WindowId, shortcut: Shortcut) {
        let Some(window) = self.window(id) else {
            return;
        };
        if window.app.is_some() {
            return self.app_shortcut(id, shortcut);
        }
        let tabs = &window.tabs;
        let active = tabs.active();
        let tab_at = |index: usize| tabs.ids().nth(index);
        let target = match shortcut {
            Shortcut::NextTab => tabs.relative_to_active(1),
            Shortcut::PreviousTab => tabs.relative_to_active(-1),
            Shortcut::TabAt(index) => tab_at(index),
            Shortcut::LastTab => tabs.ids().next_back(),
            Shortcut::MoveTabForward => return self.move_active(id, 1),
            Shortcut::MoveTabBack => return self.move_active(id, -1),
            Shortcut::NewTab => return self.open_empty_tab(id),
            Shortcut::NewWindow => return self.open_window(Vec::new()),
            // The application opens it, because it belongs to another profile.
            Shortcut::PrivateWindow => return,
            Shortcut::ReopenTab => return self.reopen_tab(id, None),
            Shortcut::FocusAddressBar => return self.focus_address_bar(id),
            Shortcut::ProfileMenu => return self.emit(id, &UiEvent::ProfileMenuRequested),
            Shortcut::DownloadMenu => return self.open_download_menu(id, Menu::Downloads),
            Shortcut::SavePage => {
                return self.request_bookmark_menu(id, BookmarkMenuTopic::VisiblePage);
            }
            Shortcut::BookmarkBar => return self.toggle_bookmark_bar(),
            Shortcut::History => return self.open_history_page(id),
            Shortcut::ClearBrowsingData => return self.ask_what_to_clear(id),
            Shortcut::CloseWindow => return self.request_close(id),
            Shortcut::CloseTab => return active.map_or((), |tab| self.close_tab(tab)),
            Shortcut::Reload => return self.on_active(active, Engine::reload),
            Shortcut::Back => return self.on_active(active, Engine::go_back),
            Shortcut::Forward => return self.on_active(active, Engine::go_forward),
        };
        if let Some(target) = target.filter(|_| target != active) {
            self.activate(target);
        }
    }

    /// Everything else is about tabs or the address bar.
    fn app_shortcut(&mut self, id: WindowId, shortcut: Shortcut) {
        let active = self.window(id).and_then(|window| window.tabs.active());
        match shortcut {
            Shortcut::NewWindow => self.open_window(Vec::new()),
            Shortcut::DownloadMenu => self.open_download_menu(id, Menu::Downloads),
            Shortcut::CloseTab | Shortcut::CloseWindow => self.request_close(id),
            Shortcut::Reload => self.on_active(active, Engine::reload),
            Shortcut::Back => self.on_active(active, Engine::go_back),
            Shortcut::Forward => self.on_active(active, Engine::go_forward),
            _ => {}
        }
    }

    fn on_active(&self, active: Option<TabId>, action: impl FnOnce(&E, TabId)) {
        if let Some(active) = active {
            action(self.engine(), active);
        }
    }
}
