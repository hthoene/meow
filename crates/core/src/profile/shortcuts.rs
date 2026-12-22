//! What the keyboard shortcuts do.

use meow_ui_protocol::{Menu, TabId, UiEvent};

use super::Profile;
use crate::{Engine, WindowId, shortcut::Shortcut};

impl<E: Engine> Profile<E> {
    pub(super) fn shortcut(&mut self, id: WindowId, shortcut: Shortcut) {
        let Some(window) = self.window(id) else {
            return;
        };
        let tabs = &window.tabs;
        let active = tabs.active();
        let tab_at = |index: usize| tabs.in_bar().nth(index);
        let target = match shortcut {
            Shortcut::NextTab => tabs.relative_to_active(1),
            Shortcut::PreviousTab => tabs.relative_to_active(-1),
            Shortcut::TabAt(index) => tab_at(index),
            Shortcut::LastTab => tabs.in_bar().next_back(),
            Shortcut::MoveTabForward => return self.move_active(id, 1),
            Shortcut::MoveTabBack => return self.move_active(id, -1),
            Shortcut::NewTab => return self.open_empty_tab(id),
            Shortcut::NewWindow => return self.open_window(Vec::new()),
            Shortcut::ReopenTab => return self.reopen_tab(id, None),
            Shortcut::FocusAddressBar => return self.focus_address_bar(id),
            Shortcut::ProfileMenu => return self.emit(id, &UiEvent::ProfileMenuRequested),
            Shortcut::DownloadMenu => return self.open_download_menu(id, Menu::Downloads),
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

    fn on_active(&self, active: Option<TabId>, action: impl FnOnce(&E, TabId)) {
        if let Some(active) = active {
            action(self.engine(), active);
        }
    }
}
