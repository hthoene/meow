//! The open tabs as the threads of modules see them.

use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use meow_module_api::{
    Error, Result,
    tabs::{self as api, TabId, TabInfo},
};
use meow_ui_protocol as protocol;

use crate::{WindowId, tabs::OpenTab};

/// A copy that the UI thread keeps up to date, so that modules never wait for it.
#[derive(Default)]
pub(crate) struct TabList(RwLock<Vec<Window>>);

/// The tabs of a window in their order.
struct Window {
    id: WindowId,
    tabs: Vec<OpenTab>,
    active: Option<protocol::TabId>,
}

impl TabList {
    pub(crate) fn insert(&self, window: WindowId, index: usize, tab: OpenTab) {
        let mut windows = self.write();
        if let Some(window) = windows.iter_mut().find(|known| known.id == window) {
            let index = index.min(window.tabs.len());
            window.tabs.insert(index, tab);
        } else {
            windows.push(Window {
                id: window,
                tabs: vec![tab],
                active: None,
            });
        }
    }

    pub(crate) fn update(&self, tab: &OpenTab) {
        let mut windows = self.write();
        let mut tabs = windows.iter_mut().flat_map(|window| &mut window.tabs);
        if let Some(known) = tabs.find(|known| known.id() == tab.id()) {
            known.clone_from(tab);
        }
    }

    /// The tabs of a window have another order or other groups.
    pub(crate) fn arrange(&self, id: WindowId, tabs: &[OpenTab]) {
        if let Some(window) = self.write().iter_mut().find(|window| window.id == id) {
            window.tabs = tabs.to_vec();
        }
    }

    pub(crate) fn move_to(&self, id: protocol::TabId, index: usize) {
        for window in self.write().iter_mut() {
            if let Some(current) = window.position(id) {
                let tab = window.tabs.remove(current);
                let index = index.min(window.tabs.len());
                window.tabs.insert(index, tab);
            }
        }
    }

    /// Returns whether the tab was there.
    pub(crate) fn remove(&self, id: protocol::TabId) -> bool {
        let mut windows = self.write();
        let window = windows
            .iter_mut()
            .find(|window| window.position(id).is_some());
        if let Some(window) = window {
            window.tabs.retain(|tab| tab.id() != id);
            true
        } else {
            false
        }
    }

    pub(crate) fn remove_window(&self, id: WindowId) {
        self.write().retain(|window| window.id != id);
    }

    /// Returns the tab that was active in the same window before.
    pub(crate) fn activate(
        &self,
        id: protocol::TabId,
        now: api::Timestamp,
    ) -> Option<protocol::TabId> {
        let mut windows = self.write();
        let window = windows
            .iter_mut()
            .find(|window| window.position(id).is_some())?;
        let previous = window.active.replace(id);
        for tab in &mut window.tabs {
            if tab.id() == id || Some(tab.id()) == previous {
                tab.use_at(now);
            }
        }
        previous.filter(|previous| window.position(*previous).is_some())
    }

    /// All tabs, or those of one window.
    pub(crate) fn all(&self, window: Option<WindowId>) -> Result<Vec<TabInfo>> {
        let windows = self.read();
        if let Some(window) = window
            && !windows.iter().any(|known| known.id == window)
        {
            return Err(no_window());
        }
        let shown = windows
            .iter()
            .filter(|known| window.is_none_or(|window| known.id == window));
        Ok(shown.flat_map(Window::describe).collect())
    }

    pub(crate) fn get(&self, id: TabId) -> Result<TabInfo> {
        let windows = self.read();
        let mut found = windows.iter().filter_map(|window| {
            let mut tabs = window.tabs.iter();
            let index = tabs.position(|tab| to_module(tab.id()) == id)?;
            Some(window.describe_tab(index, window.tabs.get(index)?))
        });
        found.next().ok_or_else(no_tab)
    }

    /// The identifier of a tab for the rest of the browser, if the tab exists.
    pub(crate) fn resolve(&self, id: TabId) -> Result<protocol::TabId> {
        Ok(self.find(id)?.1)
    }

    /// The window of a tab.
    pub(crate) fn window_of(&self, id: TabId) -> Result<WindowId> {
        Ok(self.find(id)?.0)
    }

    fn find(&self, id: TabId) -> Result<(WindowId, protocol::TabId)> {
        let windows = self.read();
        let mut tabs = windows
            .iter()
            .flat_map(|window| window.tabs.iter().map(|tab| (window.id, tab.id())));
        tabs.find(|(_, tab)| to_module(*tab) == id)
            .ok_or_else(no_tab)
    }

    fn read(&self) -> RwLockReadGuard<'_, Vec<Window>> {
        self.0.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Vec<Window>> {
        self.0.write().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Window {
    fn position(&self, id: protocol::TabId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id() == id)
    }

    fn describe(&self) -> impl Iterator<Item = TabInfo> {
        let tabs = self.tabs.iter().enumerate();
        tabs.map(|(index, tab)| self.describe_tab(index, tab))
    }

    fn describe_tab(&self, index: usize, tab: &OpenTab) -> TabInfo {
        let shown = &tab.shown;
        TabInfo::new(to_module(shown.id), window_to_module(self.id))
            .index(u32::try_from(index).unwrap_or(u32::MAX))
            .url(shown.url.as_str())
            .title(shown.title.as_str())
            .favicon(shown.icon.clone())
            .loading(shown.loading)
            .active(self.active == Some(shown.id))
            .pinned(shown.pinned)
            .asleep(shown.asleep)
            .audible(shown.media.audible)
            .muted(shown.media.muted)
            .capturing(shown.media.camera || shown.media.microphone)
            .last_active(tab.last_used())
            .key(tab.key)
            .group(shown.group.as_ref().map(|name| name.0.clone()))
    }
}

fn no_tab() -> Error {
    Error::not_found("the tab")
}

fn no_window() -> Error {
    Error::not_found("the window")
}

pub(crate) fn to_module(id: protocol::TabId) -> TabId {
    TabId::from_raw(id.0.into())
}

pub(crate) fn window_to_module(id: WindowId) -> api::WindowId {
    api::WindowId::from_raw(id.0.into())
}

/// Numbers that Meow never gave out lead to a window that does not exist.
pub(crate) fn window_from_module(id: api::WindowId) -> WindowId {
    WindowId(u32::try_from(id.raw()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_window_has_its_own_order_and_active_tab() {
        let list = TabList::default();
        let now = api::Timestamp(1);
        let tab = |id| OpenTab::new(protocol::TabId(id), "", 0, now);
        let (first, second) = (WindowId(1), WindowId(2));
        list.insert(first, 0, tab(1));
        list.insert(second, 0, tab(2));
        list.insert(second, 0, tab(3));
        assert_eq!(list.activate(protocol::TabId(1), now), None);
        assert_eq!(list.activate(protocol::TabId(2), now), None);
        assert_eq!(
            list.activate(protocol::TabId(3), now),
            Some(protocol::TabId(2))
        );

        let second = Some(second);
        let tabs = list.all(second).unwrap();
        let tabs: Vec<_> = tabs
            .iter()
            .map(|tab| (tab.id.raw(), tab.index, tab.active))
            .collect();
        assert_eq!(tabs, [(3, 0, true), (2, 1, false)]);
        assert!(list.get(TabId::from_raw(1)).unwrap().active);
        assert_eq!(list.all(None).unwrap().len(), 3);

        list.remove_window(WindowId(2));
        assert!(list.all(second).is_err());
    }
}
