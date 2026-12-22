//! The open tabs as the threads of modules see them.

use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use meow_module_api::{
    Error, Result,
    tabs::{TabId, TabInfo, WindowId},
};
use meow_ui_protocol::{self as protocol, Tab};

/// Meow has a single window.
pub(crate) const WINDOW: WindowId = WindowId::from_raw(1);

/// A copy that the UI thread keeps up to date, so that modules never wait for it.
#[derive(Default)]
pub(crate) struct TabList(RwLock<State>);

#[derive(Default)]
struct State {
    tabs: Vec<Tab>,
    active: Option<protocol::TabId>,
}

impl TabList {
    pub(crate) fn insert(&self, index: usize, tab: Tab) {
        let mut state = self.write();
        let index = index.min(state.tabs.len());
        state.tabs.insert(index, tab);
    }

    pub(crate) fn update(&self, tab: &Tab) {
        let mut state = self.write();
        if let Some(known) = state.tabs.iter_mut().find(|known| known.id == tab.id) {
            known.clone_from(tab);
        }
    }

    pub(crate) fn move_to(&self, id: protocol::TabId, index: usize) {
        let mut state = self.write();
        if let Some(current) = state.tabs.iter().position(|tab| tab.id == id) {
            let tab = state.tabs.remove(current);
            let index = index.min(state.tabs.len());
            state.tabs.insert(index, tab);
        }
    }

    pub(crate) fn remove(&self, id: protocol::TabId) {
        self.write().tabs.retain(|tab| tab.id != id);
    }

    /// Returns the tab that was active before.
    pub(crate) fn activate(&self, id: protocol::TabId) -> Option<protocol::TabId> {
        let mut state = self.write();
        let previous = state.active.replace(id);
        previous.filter(|previous| state.tabs.iter().any(|tab| tab.id == *previous))
    }

    pub(crate) fn all(&self) -> Vec<TabInfo> {
        let state = self.read();
        let tabs = state.tabs.iter().enumerate();
        tabs.map(|(index, tab)| state.describe(index, tab))
            .collect()
    }

    pub(crate) fn get(&self, id: TabId) -> Result<TabInfo> {
        let state = self.read();
        let index = state.tabs.iter().position(|tab| to_module(tab.id) == id);
        let found = index.and_then(|index| Some(state.describe(index, state.tabs.get(index)?)));
        found.ok_or_else(|| Error::not_found("the tab"))
    }

    /// The identifier of a tab for the rest of the browser, if the tab exists.
    pub(crate) fn resolve(&self, id: TabId) -> Result<protocol::TabId> {
        let state = self.read();
        let tab = state.tabs.iter().find(|tab| to_module(tab.id) == id);
        tab.map(|tab| tab.id)
            .ok_or_else(|| Error::not_found("the tab"))
    }

    fn read(&self) -> RwLockReadGuard<'_, State> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, State> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
    }
}

impl State {
    fn describe(&self, index: usize, tab: &Tab) -> TabInfo {
        TabInfo::new(to_module(tab.id), WINDOW)
            .index(u32::try_from(index).unwrap_or(u32::MAX))
            .url(tab.url.as_str())
            .title(tab.title.as_str())
            .favicon(tab.icon.clone())
            .loading(tab.loading)
            .active(self.active == Some(tab.id))
    }
}

pub(crate) fn to_module(id: protocol::TabId) -> TabId {
    TabId::from_raw(id.0.into())
}
