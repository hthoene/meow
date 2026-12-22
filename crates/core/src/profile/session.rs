//! Remembers the open tabs for the next start and closed ones for a while.

use std::{
    fs, io,
    mem::{replace, take},
    path::Path,
    thread::{self, JoinHandle},
    time::Duration,
};

use meow_ui_protocol::{ClosedTabId, StartTabs, TabSettings, UiEvent};
use tracing::{error, warn};

use super::Profile;
use crate::{
    ProfileFolder, WindowId,
    closed_tabs::{ClosedTabs, FormerPlace},
    engine::{Engine, WindowContent},
    session::{SavedTab, SavedWindow, Session},
    tabs::{OpenTab, Place},
    window::Window,
    writer::Writer,
};

/// How long changes are collected before they are stored.
const DELAY: Duration = Duration::from_secs(3);
/// Someone who leaves Meow closes all windows shortly after each other.
const LEAVING_MILLISECONDS: u64 = 10_000;

/// The tabs of the last run, which are read while the engine starts.
pub(super) enum Saved {
    Loading(JoinHandle<(Session, ClosedTabs)>),
    Nothing,
}

impl Saved {
    pub(super) fn load(folder: &ProfileFolder) -> Self {
        let (session, closed) = (folder.session(), folder.closed_tabs());
        Self::Loading(thread::spawn(move || {
            (read(&session), ClosedTabs::open(Some(closed)))
        }))
    }

    fn take(&mut self) -> (Session, ClosedTabs) {
        let Self::Loading(loading) = replace(self, Self::Nothing) else {
            return <_>::default();
        };
        loading.join().unwrap_or_else(|_| {
            error!("cannot restore the open tabs");
            <_>::default()
        })
    }
}

fn read(path: &Path) -> Session {
    let read = fs::read(path).and_then(|content| Ok(serde_json::from_slice(&content)?));
    read.unwrap_or_else(|cause| {
        if cause.kind() != io::ErrorKind::NotFound {
            warn!(kind = ?cause.kind(), "cannot read the open tabs");
        }
        Session::default()
    })
}

/// What a profile remembers about its tabs.
#[derive(Default)]
pub(super) struct Memory {
    pub(super) closed: ClosedTabs,
    /// None if nothing is stored.
    writer: Option<Writer<Session>>,
    /// Whether changes wait for the next reminder.
    is_waiting: bool,
    /// Windows that open once the first one is visible.
    restoring: Vec<SavedWindow>,
    /// Windows that closed lately, with the time in milliseconds.
    left: Vec<(u64, SavedWindow)>,
    /// All windows close together, because Meow restarts for an update.
    is_restarting: bool,
}

impl<E: Engine> Profile<E> {
    /// Opens the first window with the tabs of the last time, and these addresses in front of them.
    pub(super) fn open_first_window(&mut self, addresses: &[String]) {
        let (session, closed) = self.data.saved.take();
        self.memory.closed = closed;
        if !self.is_temporary() {
            let path = self.data.folder.session();
            self.memory.writer = Some(Writer::new(path, "open tabs"));
        }
        let tabs = session.windows.iter().flat_map(|window| &window.tabs);
        self.last_key = tabs.map(|tab| tab.key).max().unwrap_or_default();
        let continues = self.data.settings.get().tabs.start == StartTabs::Continue;
        let continues = continues || session.is_restarting;
        let mut windows = session.windows;
        if let Some(address) = addresses.first().filter(|_| continues) {
            self.bring_to_front(&mut windows, address);
        }
        let mut windows = windows.into_iter();
        let first = if continues {
            windows.next().unwrap_or_default()
        } else {
            for window in windows.by_ref() {
                self.remember_window(window);
            }
            SavedWindow::default()
        };
        self.memory.restoring = windows.collect();
        self.forget_old_tabs();
        self.restore_window(first, addresses);
    }

    /// The window with this address comes first, because its tab is about to be shown.
    fn bring_to_front(&self, windows: &mut [SavedWindow], address: &str) {
        let Some(wanted) = self.wanted(address) else {
            return;
        };
        let has_it = |window: &SavedWindow| window.tabs.iter().any(|tab| tab.leads_to(&wanted));
        if let Some(position) = windows.iter().position(has_it)
            && let Some(windows) = windows.get_mut(..=position)
        {
            windows.rotate_right(1);
        }
    }

    fn restore_window(&mut self, saved: SavedWindow, addresses: &[String]) -> WindowId {
        let id = self.engine().open_window(self.id(), WindowContent::Browser);
        self.windows.push(Window::new(id));
        let active = saved.tabs.get(saved.active).map(|tab| tab.key);
        let mut shown = None;
        for tab in saved.tabs {
            let key = tab.key;
            let tab = tab.open(self.engine().next_tab_id());
            if active == Some(key) {
                shown = Some(tab.id());
            }
            self.add(id, tab, Place::End, false);
        }
        if addresses.is_empty() {
            let first = self.window(id).and_then(|window| window.tabs.ids().next());
            match shown.or(first) {
                Some(tab) => self.activate(tab),
                None => self.open_new_tab_page(id),
            }
        }
        self.settle_gathered(id);
        for (index, address) in addresses.iter().enumerate() {
            let wanted = self.wanted(address);
            match wanted.and_then(|wanted| self.find_open(&wanted, None)) {
                Some(open) if index == 0 => self.activate(open),
                Some(_) => {}
                None => drop(self.open_tab(id, address, Place::End, index == 0)),
            }
        }
        id
    }

    /// Called once a window is visible. The other ones follow the first, which stays in front.
    pub(super) fn continue_restoring(&mut self, shown: WindowId) {
        for window in take(&mut self.memory.restoring) {
            let id = self.restore_window(window, &[]);
            if let Some(window) = self.window_mut(id) {
                window.behind = Some(shown);
            }
        }
        if let Some(front) = self.window(shown).and_then(|window| window.behind) {
            self.engine().focus_window(front);
        }
    }

    /// Stores the open tabs soon.
    pub(super) fn remember_tabs(&mut self) {
        if self.memory.writer.is_some() && !self.memory.is_waiting {
            self.memory.is_waiting = true;
            self.engine().remind(self.id(), DELAY);
        }
    }

    pub(super) fn save_tabs(&mut self) {
        self.memory.is_waiting = false;
        if self.is_deleted {
            return;
        }
        self.forget_old_tabs();
        let mut windows: Vec<_> = self
            .windows
            .iter()
            .map(|window| match &window.closing {
                Some(closing) => closing.clone(),
                None => self.describe_window(window),
            })
            .collect();
        let left = self.memory.left.iter().map(|(_, window)| window.clone());
        if self.memory.is_restarting {
            windows.extend(left);
        } else if self.windows.is_empty() {
            windows.extend(left.rev());
        }
        windows.extend(self.memory.restoring.iter().cloned());
        windows.retain(|window| !window.tabs.is_empty());
        if let Some(writer) = &self.memory.writer {
            writer.save(Session {
                is_restarting: self.memory.is_restarting,
                windows,
            });
        }
    }

    fn describe_window(&self, window: &Window) -> SavedWindow {
        let now = self.now();
        let mut active = 0;
        let mut tabs = Vec::new();
        for tab in window.tabs.all() {
            let Some(mut saved) = self.describe_tab(tab) else {
                continue;
            };
            if window.tabs.active() == Some(tab.id()) {
                active = tabs.len();
                saved.last_used = now;
            }
            tabs.push(saved);
        }
        SavedWindow { tabs, active }
    }

    /// A warning has to appear again instead of leading to nothing.
    fn describe_tab(&self, tab: &OpenTab) -> Option<SavedTab> {
        let mut saved = SavedTab::new(tab)?;
        if let Some(website) = self.warnings.website(&saved.url) {
            website.clone_into(&mut saved.url);
        }
        Some(saved)
    }

    pub(super) fn close_window(&mut self, id: WindowId) {
        let Some(window) = self.window(id) else {
            return;
        };
        if window.closing.is_none() {
            let saved = self.describe_window(window);
            if let Some(window) = self.window_mut(id) {
                window.closing = Some(saved);
            }
        }
        self.engine().close_window(id);
    }

    /// Closes all windows for a restart, unless a page keeps its tab open.
    pub(crate) fn close_windows(&mut self) {
        self.requested = None;
        self.memory.is_restarting = true;
        self.memory.left.clear();
        let windows: Vec<_> = self.windows.iter().map(|window| window.id).collect();
        for window in windows {
            self.close_window(window);
        }
    }

    /// Meow does not restart after all.
    pub(crate) fn abandon_restart(&mut self) {
        self.memory.is_restarting = false;
    }

    /// The user goes on in a window that was about to close.
    pub(super) fn keep_window(&mut self, id: WindowId) {
        let window = self.window_mut(id);
        let Some(closing) = window.and_then(|window| window.closing.take()) else {
            return;
        };
        // Some tabs may be gone already.
        for tab in closing.tabs {
            let window = self.window(id);
            let mut open = window.iter().flat_map(|window| window.tabs.all());
            if !open.any(|open| open.key == tab.key) {
                self.memory.closed.add(tab, self.now(), None);
            }
        }
        self.save_closed_tabs();
    }

    pub(super) fn forget_window(&mut self, id: WindowId) {
        let Some(position) = self.windows.iter().position(|window| window.id == id) else {
            return;
        };
        let window = self.windows.remove(position);
        let saved = window.closing.clone();
        let saved = saved.unwrap_or_else(|| self.describe_window(&window));
        let now = self.now();
        let is_recent = |at: u64| now.0.saturating_sub(at) < LEAVING_MILLISECONDS;
        if !self.memory.is_restarting {
            self.memory.left.retain(|(at, _)| is_recent(*at));
            if !self.windows.is_empty() {
                self.remember_window(saved.clone());
                self.save_closed_tabs();
            }
        }
        self.memory.left.push((now.0, saved));
        if self.windows.is_empty() {
            self.reopen_left_windows();
            self.save_tabs();
        } else {
            self.remember_tabs();
        }
    }

    /// The windows return with the next start, so their tabs are not closed ones.
    fn reopen_left_windows(&mut self) {
        let left = self.memory.left.iter().flat_map(|(_, window)| &window.tabs);
        let keys: Vec<_> = left.map(|tab| tab.key).collect();
        self.memory.closed.forget(&keys);
        self.save_closed_tabs();
    }

    /// Returns what can bring the tab back.
    pub(super) fn remember_closed(
        &mut self,
        window: WindowId,
        index: usize,
        tab: &OpenTab,
    ) -> Option<ClosedTabId> {
        let saved = self.describe_tab(tab)?;
        let tabs = self.window(window).map(|window| window.tabs.all());
        let left = index.checked_sub(1).and_then(|left| tabs?.get(left));
        let place = FormerPlace {
            window,
            left: left.map(|tab| tab.key),
            index,
        };
        let closed = self.memory.closed.add(saved, self.now(), Some(place));
        self.save_closed_tabs();
        Some(closed)
    }

    fn remember_window(&mut self, window: SavedWindow) {
        for tab in window.tabs {
            self.memory.closed.add(tab, self.now(), None);
        }
    }

    pub(super) fn save_closed_tabs(&self) {
        let settings = &self.data.settings.get().tabs;
        self.memory.closed.save(settings.keep_closed);
    }

    fn forget_old_tabs(&mut self) {
        let days = self.data.settings.get().tabs.closed_days;
        if self.memory.closed.forget_old(self.now(), days) {
            self.save_closed_tabs();
        }
    }

    /// Brings back this tab, or the one that was closed last, to its place.
    pub(super) fn reopen_tab(&mut self, window: WindowId, id: Option<ClosedTabId>) {
        let Some((tab, place)) = self.memory.closed.take(id) else {
            return;
        };
        self.save_closed_tabs();
        let target = self.bring_back(window, tab, place, true);
        if target != window {
            self.engine().focus_window(target);
        }
    }

    /// Opens a closed tab at its place, or in `window` if that is gone. Returns the window.
    pub(super) fn bring_back(
        &mut self,
        window: WindowId,
        tab: SavedTab,
        place: Option<FormerPlace>,
        foreground: bool,
    ) -> WindowId {
        let mut tab = tab.open(self.engine().next_tab_id());
        if tab.key == 0 {
            tab.key = self.next_key();
        }
        let place = place.filter(|place| self.has_window(place.window));
        let target = place.map_or(window, |place| place.window);
        self.add(target, tab, self.place_of(place), foreground);
        target
    }

    fn place_of(&self, former: Option<FormerPlace>) -> Place {
        let Some(former) = former else {
            return Place::End;
        };
        let window = self.window(former.window);
        let mut tabs = window.iter().flat_map(|window| window.tabs.all());
        let left = tabs.find(|tab| Some(tab.key) == former.left);
        left.map_or(Place::At(former.index), |left| Place::After(left.id()))
    }

    pub(super) fn set_tab_settings(&mut self, tabs: TabSettings) {
        self.data
            .settings
            .update(|settings| settings.tabs = tabs.clone());
        self.forget_old_tabs();
        self.save_closed_tabs();
        self.emit_to_all(&UiEvent::TabSettingsChanged { settings: tabs });
    }
}
