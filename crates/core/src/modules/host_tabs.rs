//! Tabs for modules.

use std::{
    sync::mpsc::{Receiver, channel},
    time::Duration,
};

use meow_module_api::{
    Error, ErrorKind, Result,
    tabs::{NewTab, TabId, TabInfo, TabState, Tabs, WindowId},
};
use meow_ui_protocol::EntryName;

use super::{
    host::ModuleHost,
    mailbox::{TabAction, Task},
    own_pages,
    tab_list::{to_module, window_from_module},
};

/// Opening something takes a moment on the UI thread. At the start and at the end nobody answers there.
const OPENING_LIMIT: Duration = Duration::from_secs(5);

/// The answer of the UI thread.
pub(super) fn wait_for<T>(answer: &Receiver<T>) -> Result<T> {
    let answer = answer.recv_timeout(OPENING_LIMIT);
    answer.map_err(|_| Error::new(ErrorKind::Interrupted, "Meow did not open it in time"))
}

impl ModuleHost {
    /// Everything else would lead an add-on out of its limits. `javascript:` runs in whatever page the tab
    /// shows, and some addresses of Chromium end the browser.
    fn check_address(&self, address: &str) -> Result<()> {
        let is_web = ["http://", "https://"].iter().any(|scheme| {
            let start = address.get(..scheme.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(scheme))
        });
        let is_own = own_pages::split(address).is_some_and(|(module, _)| *module == *self.module);
        if !self.is_add_on || is_web || is_own || matches!(address, "" | "about:blank") {
            return Ok(());
        }
        Err(Error::new(
            ErrorKind::PermissionDenied,
            "an add-on can only open websites and its own pages",
        ))
    }

    fn change_tab(&self, tab: TabId, action: TabAction) -> Result<()> {
        let tab = self.shared.tabs.resolve(tab)?;
        let weight = match &action {
            TabAction::Navigate(address) => address.len(),
            _ => 0,
        };
        self.post(weight, Task::ChangeTab(tab, action))
    }

    /// Those that are still open, because tabs can close at any time.
    fn resolve_open(&self, tabs: &[TabId]) -> Vec<meow_ui_protocol::TabId> {
        let open = tabs.iter().map(|tab| self.shared.tabs.resolve(*tab));
        open.filter_map(Result::ok).collect()
    }
}

impl Tabs for ModuleHost {
    fn list(&self, window: Option<WindowId>) -> Result<Vec<TabInfo>> {
        self.shared.tabs.all(window.map(window_from_module))
    }

    fn get(&self, tab: TabId) -> Result<TabInfo> {
        self.shared.tabs.get(tab)
    }

    fn create(&self, tab: NewTab) -> Result<TabId> {
        self.check_address(&tab.url)?;
        if let Some(window) = tab.window {
            self.shared.tabs.all(Some(window_from_module(window)))?;
        }
        if tab.pinned || tab.asleep || tab.index.is_some() || tab.state.is_some() {
            return Err(Error::unsupported(
                "opening a tab pinned, asleep, at a position or with a state",
            ));
        }
        let (opened, id) = channel();
        self.post(tab.url.len(), Task::OpenTab { tab, opened })?;
        Ok(to_module(wait_for(&id)?))
    }

    fn close(&self, tab: TabId) -> Result<()> {
        self.change_tab(tab, TabAction::Close)
    }

    fn activate(&self, tab: TabId) -> Result<()> {
        self.change_tab(tab, TabAction::Activate)
    }

    fn move_to(&self, tab: TabId, window: WindowId, index: u32) -> Result<()> {
        let window = window_from_module(window);
        self.shared.tabs.all(Some(window))?;
        if self.shared.tabs.window_of(tab)? != window {
            return Err(Error::unsupported("moving a tab to another window"));
        }
        self.change_tab(tab, TabAction::Move(index))
    }

    fn navigate(&self, tab: TabId, url: &str) -> Result<()> {
        self.check_address(url)?;
        self.change_tab(tab, TabAction::Navigate(url.to_owned()))
    }

    fn reload(&self, tab: TabId, bypass_cache: bool) -> Result<()> {
        if bypass_cache {
            return Err(Error::unsupported("reloading without the cache"));
        }
        self.change_tab(tab, TabAction::Reload)
    }

    fn stop(&self, tab: TabId) -> Result<()> {
        self.change_tab(tab, TabAction::Stop)
    }

    fn go(&self, tab: TabId, steps: i32) -> Result<()> {
        match steps {
            -1 => self.change_tab(tab, TabAction::Back),
            1 => self.change_tab(tab, TabAction::Forward),
            _ => Err(Error::unsupported("moving several pages at once")),
        }
    }

    fn set_pinned(&self, tab: TabId, pinned: bool) -> Result<()> {
        self.change_tab(tab, TabAction::Pin(pinned))
    }

    fn set_muted(&self, _tab: TabId, _muted: bool) -> Result<()> {
        Err(Error::unsupported("muting tabs"))
    }

    fn set_zoom(&self, _tab: TabId, _factor: f64) -> Result<()> {
        Err(Error::unsupported("zooming"))
    }

    fn sleep(&self, tab: TabId) -> Result<()> {
        self.change_tab(tab, TabAction::Sleep)
    }

    fn wake(&self, tab: TabId) -> Result<()> {
        self.change_tab(tab, TabAction::Wake)
    }

    fn memory(&self, _tab: TabId) -> Result<u64> {
        Err(Error::unsupported("measuring the memory of tabs"))
    }

    fn capture_state(&self, _tab: TabId) -> Result<TabState> {
        Err(Error::unsupported("saving the state of tabs"))
    }

    fn gather(&self, tabs: &[TabId], name: &str) -> Result<()> {
        let name = Some(name).filter(|name| !name.is_empty());
        let task = Task::GatherTabs {
            tabs: self.resolve_open(tabs),
            name: name.map(|name| EntryName(name.to_owned())),
        };
        self.post(size_of_val(tabs) + name.map_or_default(str::len), task)
    }

    fn close_unused(&self, tabs: &[TabId], notice_minutes: u32) -> Result<()> {
        let task = Task::CloseUnused {
            tabs: self.resolve_open(tabs),
            notice_minutes,
        };
        self.post(size_of_val(tabs), task)
    }
}
