//! Keeps tabs of the same website together.

use meow_ui_protocol::{GroupName, TabId, TabPlace, UiEvent};

use super::{Profile, unused::Candidate};
use crate::{WindowId, engine::Engine, tabs::OpenTab, website::website};

impl<E: Engine> Profile<E> {
    /// Puts the tabs of a window into their groups. That waits while the user is about to use the tab bar,
    /// and while tabs close together.
    pub(super) fn arrange(&mut self, id: WindowId) {
        let is_busy = self.tidying.busy.contains(&id);
        if is_busy || self.tidying.candidates.iter().any(Candidate::is_leaving) {
            return;
        }
        let has_groups = self.data.settings.get().tabs.group_websites;
        let Some(window) = self.window_mut(id) else {
            return;
        };
        if window.closing.is_some() {
            return;
        }
        let before: Vec<_> = window.tabs.ids().collect();
        if window.tabs.arrange(has_groups) {
            self.report_arranged(id, &before);
        }
    }

    pub(super) fn arrange_all(&mut self) {
        let windows: Vec<_> = self.windows.iter().map(|window| window.id).collect();
        for window in windows {
            self.arrange(window);
        }
    }

    fn report_arranged(&mut self, id: WindowId, before: &[TabId]) {
        let Some(window) = self.window(id) else {
            return;
        };
        let tabs = window.tabs.all();
        self.tell_modules_arranged(id, before, tabs);
        let place = |tab: &OpenTab| TabPlace {
            id: tab.id(),
            group: tab.shown.group.clone(),
        };
        let tabs = tabs.iter().map(place).collect();
        self.emit(id, &UiEvent::TabsArranged { tabs });
        self.remember_tabs();
    }

    /// Called after the address of a tab changed.
    pub(super) fn follow_website(&mut self, id: TabId) {
        let Some(tab) = self.tab_mut(id) else {
            return;
        };
        let website = website(&tab.shown.url);
        if website != tab.website {
            tab.website = website;
            tab.is_new_there = true;
            if let Some(window) = self.window_of(id) {
                self.arrange(window);
            }
        }
    }

    pub(super) fn activate_group(&mut self, window: WindowId, group: &GroupName) {
        let tabs = self.window(window).map(|window| &window.tabs);
        if let Some(tab) = tabs.and_then(|tabs| tabs.last_used_of(group)) {
            self.activate_from_bar(window, tab);
        }
    }

    pub(super) fn move_group(&mut self, id: WindowId, group: &GroupName, before: Option<TabId>) {
        let Some(window) = self.window_mut(id) else {
            return;
        };
        let order: Vec<_> = window.tabs.ids().collect();
        if window.tabs.move_group(group, before) {
            self.report_arranged(id, &order);
        }
    }
}
