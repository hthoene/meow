//! Ends the pages of tabs while the data below them changes, and brings them back.

use meow_ui_protocol::TabId;

use super::{
    Profile,
    operation::{Goal, Operation, Stage},
};
use crate::{WindowId, engine::Engine, tabs::OpenTab};

impl<E: Engine> Profile<E> {
    /// The tabs of all windows for which this holds.
    pub(super) fn tabs_with(&self, holds: impl Fn(&OpenTab) -> bool) -> Vec<TabId> {
        let tabs = self.windows.iter().flat_map(|window| window.tabs.all());
        tabs.filter(|tab| holds(tab)).map(OpenTab::id).collect()
    }

    /// Ends the pages of these tabs, and remembers which of them had one.
    pub(super) fn unload(&mut self, tabs: &[TabId], stage: fn(Vec<TabId>) -> Stage) {
        let awake: Vec<_> = tabs.iter().filter(|tab| !self.is_asleep(**tab)).collect();
        if let Some(operation) = &mut self.accounts.current {
            operation.unloaded.extend(awake);
        }
        self.enter_stage(stage(tabs.to_vec()));
        for tab in tabs {
            self.engine().unload_tab(*tab);
        }
        if tabs.is_empty() {
            self.finish_unloading();
        }
    }

    /// The engine does not know the tab any more, or the user closed it.
    pub(in crate::profile) fn miss_page(&mut self, tab: TabId) {
        let current = self.accounts.current.as_mut();
        if let Some(Operation {
            stage: Stage::Unloading(tabs) | Stage::Leaving(tabs),
            ..
        }) = current
            && let Some(position) = tabs.iter().position(|known| *known == tab)
        {
            tabs.remove(position);
            if tabs.is_empty() {
                self.finish_unloading();
            }
        }
    }

    fn finish_unloading(&mut self) {
        match self
            .accounts
            .current
            .as_ref()
            .map(|it| (&it.stage, &it.goal))
        {
            Some((Stage::Leaving(_), _)) => self.finish_leaving(),
            Some((_, Goal::Forget { .. })) => self.remove_forgotten(),
            _ => self.read_leaving(),
        }
    }

    /// Nobody knows what the second storage contains.
    pub(super) fn leave_storage(&mut self, goal: Goal, unloaded: Vec<TabId>) {
        self.accounts.current = Some(Operation {
            unloaded,
            ..Operation::new(goal)
        });
        let tabs = self.tabs_with(|tab| tab.is_in_engine && tab.account.is_some());
        self.unload(&tabs, Stage::Leaving);
    }

    pub(super) fn finish_leaving(&mut self) {
        self.engine().drop_accounts(self.id());
        self.accounts.owners.clear();
        self.finish_operation();
    }

    pub(super) fn bring_back_page(&mut self, tab: TabId) {
        if !self.is_in_engine(tab) {
            self.load(tab);
        }
        let window = self.window_of(tab).and_then(|window| self.window(window));
        let window = window.filter(|window| window.shown && window.tabs.active() == Some(tab));
        if let Some(window) = window.map(|window| window.id) {
            self.show_page(window, tab);
        }
    }

    /// Shows the page of the active tab, or nothing if that has none yet.
    pub(in crate::profile) fn show_page(&self, window: WindowId, tab: TabId) {
        if self.is_in_engine(tab) {
            self.engine().show_tab(tab);
        } else {
            self.engine().show_nothing(window);
        }
    }
}
