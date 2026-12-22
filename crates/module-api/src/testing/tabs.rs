//! Tabs and windows of the simulated browser.

use super::TestHost;
use crate::{
    error::{Error, Result},
    tabs::{
        Bounds, NewTab, NewWindow, TabId, TabInfo, TabState, Tabs, WindowId, WindowInfo,
        WindowState, Windows,
    },
};

impl TestHost {
    fn change_tab(&self, tab: TabId, change: impl FnOnce(&mut TabInfo)) -> Result<()> {
        let mut state = self.state();
        let info = state.tabs.iter_mut().find(|info| info.id == tab);
        change(info.ok_or_else(|| Error::not_found("tab"))?);
        Ok(())
    }

    fn change_window(&self, id: WindowId, change: impl FnOnce(&mut WindowInfo)) -> Result<()> {
        let mut state = self.state();
        let info = state.windows.iter_mut().find(|info| info.id == id);
        change(info.ok_or_else(|| Error::not_found("window"))?);
        Ok(())
    }
}

impl Tabs for TestHost {
    fn list(&self, window: Option<WindowId>) -> Result<Vec<TabInfo>> {
        let state = self.state();
        let wanted = |tab: &&TabInfo| window.is_none_or(|window| tab.window == window);
        Ok(state.tabs.iter().filter(wanted).cloned().collect())
    }

    fn get(&self, tab: TabId) -> Result<TabInfo> {
        let state = self.state();
        let info = state.tabs.iter().find(|info| info.id == tab);
        info.cloned().ok_or_else(|| Error::not_found("tab"))
    }

    fn create(&self, tab: NewTab) -> Result<TabId> {
        self.note(format_args!("tabs.create {}", tab.url));
        let id = self.add_tab(&tab.url);
        self.change_tab(id, |info| {
            info.window = tab.window.unwrap_or(info.window);
            info.pinned = tab.pinned;
            info.asleep = tab.asleep;
            info.opener = tab.opener;
            info.title = tab.title.unwrap_or_default();
        })?;
        Ok(id)
    }

    fn close(&self, tab: TabId) -> Result<()> {
        self.note(format_args!("tabs.close {tab}"));
        Tabs::get(self, tab)?;
        self.state().tabs.retain(|info| info.id != tab);
        Ok(())
    }

    fn activate(&self, tab: TabId) -> Result<()> {
        self.note(format_args!("tabs.activate {tab}"));
        let window = Tabs::get(self, tab)?.window;
        for info in &mut self.state().tabs {
            if info.window == window {
                info.active = info.id == tab;
            }
        }
        Ok(())
    }

    fn move_to(&self, tab: TabId, window: WindowId, index: u32) -> Result<()> {
        self.note(format_args!("tabs.move_to {tab} {window} {index}"));
        self.change_tab(tab, |info| {
            info.window = window;
            info.index = index;
        })
    }

    fn navigate(&self, tab: TabId, url: &str) -> Result<()> {
        self.note(format_args!("tabs.navigate {tab} {url}"));
        self.change_tab(tab, |info| url.clone_into(&mut info.url))
    }

    fn reload(&self, tab: TabId, bypass_cache: bool) -> Result<()> {
        self.note(format_args!("tabs.reload {tab} {bypass_cache}"));
        self.change_tab(tab, |_| {})
    }

    fn stop(&self, tab: TabId) -> Result<()> {
        self.note(format_args!("tabs.stop {tab}"));
        self.change_tab(tab, |info| info.loading = false)
    }

    fn go(&self, tab: TabId, steps: i32) -> Result<()> {
        self.note(format_args!("tabs.go {tab} {steps}"));
        self.change_tab(tab, |_| {})
    }

    fn set_pinned(&self, tab: TabId, pinned: bool) -> Result<()> {
        self.note(format_args!("tabs.set_pinned {tab} {pinned}"));
        self.change_tab(tab, |info| info.pinned = pinned)
    }

    fn set_muted(&self, tab: TabId, muted: bool) -> Result<()> {
        self.note(format_args!("tabs.set_muted {tab} {muted}"));
        self.change_tab(tab, |info| info.muted = muted)
    }

    fn set_zoom(&self, tab: TabId, factor: f64) -> Result<()> {
        self.note(format_args!("tabs.set_zoom {tab} {factor}"));
        self.change_tab(tab, |_| {})
    }

    fn sleep(&self, tab: TabId) -> Result<()> {
        self.note(format_args!("tabs.sleep {tab}"));
        self.change_tab(tab, |info| info.asleep = true)
    }

    fn wake(&self, tab: TabId) -> Result<()> {
        self.note(format_args!("tabs.wake {tab}"));
        self.change_tab(tab, |info| info.asleep = false)
    }

    fn memory(&self, tab: TabId) -> Result<u64> {
        let asleep = Tabs::get(self, tab)?.asleep;
        Ok(if asleep { 0 } else { 100_000_000 })
    }

    fn capture_state(&self, tab: TabId) -> Result<TabState> {
        Tabs::get(self, tab).map(|info| TabState(info.url.into_bytes()))
    }

    fn gather(&self, tabs: &[TabId], name: &str) -> Result<()> {
        self.note(format_args!("tabs.gather {} {name}", numbers(tabs)));
        let name = Some(name).filter(|name| !name.is_empty());
        for tab in tabs {
            self.change_tab(*tab, |info| info.gathered = name.map(str::to_owned))?;
        }
        Ok(())
    }

    fn close_unused(&self, tabs: &[TabId], notice_minutes: u32) -> Result<()> {
        self.note(format_args!(
            "tabs.close_unused {} {notice_minutes}",
            numbers(tabs)
        ));
        self.state().tabs.retain(|info| !tabs.contains(&info.id));
        Ok(())
    }
}

impl Windows for TestHost {
    fn list(&self) -> Result<Vec<WindowInfo>> {
        Ok(self.state().windows.clone())
    }

    fn get(&self, window: WindowId) -> Result<WindowInfo> {
        let state = self.state();
        let info = state.windows.iter().find(|info| info.id == window);
        info.cloned().ok_or_else(|| Error::not_found("window"))
    }

    fn create(&self, window: NewWindow) -> Result<WindowId> {
        self.note(format_args!("windows.create {} tabs", window.tabs.len()));
        let id = WindowId::from_raw(self.next_id());
        let bounds = Bounds {
            x: 0,
            y: 0,
            width: 1280,
            height: 800,
        };
        let info = WindowInfo::new(id, window.bounds.unwrap_or(bounds));
        let info = info.state(window.state).private(window.private);
        self.state().windows.push(info);
        for tab in window.tabs {
            Tabs::create(self, tab.window(id))?;
        }
        Ok(id)
    }

    fn close(&self, window: WindowId) -> Result<()> {
        self.note(format_args!("windows.close {window}"));
        let mut state = self.state();
        state.windows.retain(|info| info.id != window);
        state.tabs.retain(|info| info.window != window);
        Ok(())
    }

    fn focus(&self, window: WindowId) -> Result<()> {
        self.note(format_args!("windows.focus {window}"));
        self.change_window(window, |info| info.focused = true)
    }

    fn set_state(&self, window: WindowId, state: WindowState) -> Result<()> {
        self.note(format_args!("windows.set_state {window} {state}"));
        self.change_window(window, |info| info.state = state)
    }

    fn set_bounds(&self, window: WindowId, bounds: Bounds) -> Result<()> {
        let Bounds {
            x,
            y,
            width,
            height,
        } = bounds;
        self.note(format_args!(
            "windows.set_bounds {window} {x} {y} {width} {height}"
        ));
        self.change_window(window, |info| info.bounds = bounds)
    }
}

fn numbers(tabs: &[TabId]) -> String {
    let numbers: Vec<_> = tabs.iter().map(TabId::to_string).collect();
    numbers.join(",")
}
