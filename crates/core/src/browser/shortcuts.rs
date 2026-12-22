//! What the keyboard shortcuts do.

use meow_ui_protocol::TabId;

use super::Browser;
use crate::{Engine, shortcut::Shortcut};

impl<E: Engine> Browser<E> {
    pub(super) fn shortcut(&mut self, shortcut: Shortcut) {
        let active = self.tabs.active();
        let tab_at = |index: usize| self.tabs.all().get(index).map(|tab| tab.id);
        let target = match shortcut {
            Shortcut::NextTab => self.tabs.relative_to_active(1),
            Shortcut::PreviousTab => self.tabs.relative_to_active(-1),
            Shortcut::TabAt(index) => tab_at(index),
            Shortcut::LastTab => self.tabs.all().last().map(|tab| tab.id),
            Shortcut::MoveTabForward => return self.move_active(1),
            Shortcut::MoveTabBack => return self.move_active(-1),
            Shortcut::NewTab => return self.open_empty_tab(),
            Shortcut::FocusAddressBar => return self.focus_address_bar(),
            Shortcut::CloseWindow => return self.close_window(),
            Shortcut::CloseTab => return self.on_active(Engine::close_tab),
            Shortcut::Reload => return self.on_active(Engine::reload),
            Shortcut::Back => return self.on_active(Engine::go_back),
            Shortcut::Forward => return self.on_active(Engine::go_forward),
        };
        if let Some(target) = target.filter(|_| target != active) {
            self.activate(target);
        }
    }

    fn on_active(&self, action: impl FnOnce(&E, TabId)) {
        if let Some(active) = self.tabs.active() {
            action(&self.engine, active);
        }
    }

    fn move_active(&mut self, offset: isize) {
        if let Some((id, index)) = self.tabs.move_active(offset) {
            self.report_move(id, index);
        }
    }
}
