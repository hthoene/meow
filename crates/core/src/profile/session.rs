//! Remembers the open tabs for the next start and closed ones for a while.

mod saving;

use std::{
    iter,
    mem::{replace, take},
    thread::{self, JoinHandle},
};

use meow_ui_protocol::{AppId, ClosedTabId, StartTabs, TabSettings, UiEvent};
use tracing::{error, warn};

use super::Profile;
use crate::{
    ProfileFolder, WindowId,
    accounts::AccountList,
    apps::Apps,
    closed_tabs::{ClosedTabs, FormerPlace},
    engine::{Engine, WindowContent},
    session::{SavedWindow, Session},
    stored_file::StoredFile,
    tabs::{OpenTab, Place},
    visits::{VisitAnswer, Visits},
    window::Window,
    writer::Writer,
};

/// Someone who leaves Meow closes all windows shortly after each other.
const LEAVING_MILLISECONDS: u64 = 10_000;

/// Includes the permissions of visits that did not end.
type LastTime = (
    Session,
    ClosedTabs,
    Vec<VisitAnswer>,
    Apps,
    Option<AccountList>,
);

/// What is left of the last run, which is read while the engine starts.
pub(super) enum Saved {
    Loading(JoinHandle<LastTime>),
    Nothing,
}

impl Saved {
    pub(super) fn load(folder: &ProfileFolder) -> Self {
        let (session, closed) = (folder.session(), folder.closed_tabs());
        let (visits, apps) = (folder.visits(), folder.apps());
        let (accounts, account_data) = (folder.accounts(), folder.account_data());
        Self::Loading(thread::spawn(move || {
            let visits = Visits::read(&visits);
            (
                read(&session),
                ClosedTabs::open(closed),
                visits,
                Apps::open(apps),
                AccountList::open(&accounts, &account_data),
            )
        }))
    }

    fn take(&mut self) -> LastTime {
        let Self::Loading(loading) = replace(self, Self::Nothing) else {
            return <_>::default();
        };
        loading.join().unwrap_or_else(|_| {
            error!("cannot restore the open tabs");
            <_>::default()
        })
    }
}

fn read(file: &StoredFile) -> Session {
    let read = file.read().unwrap_or_else(|cause| {
        warn!(kind = ?cause.kind(), "cannot read the open tabs");
        None
    });
    read.unwrap_or_default()
}

/// What a profile remembers about its tabs.
#[derive(Default)]
pub(super) struct Memory {
    pub(super) closed: ClosedTabs,
    /// The windows with tabs, until the first one opens. An app can be open before, or stay open after the
    /// last one.
    pub(super) last_time: Option<Session>,
    /// None if nothing is stored.
    writer: Option<Writer<Session>>,
    /// Whether changes wait for the next reminder.
    is_waiting: bool,
    /// Windows that open once the first one is visible.
    restoring: Vec<SavedWindow>,
    /// Windows that closed lately, with the time in milliseconds.
    left: Vec<(u64, SavedWindow)>,
    /// Installed websites that were open before a restart and already closed.
    left_apps: Vec<AppId>,
    /// All windows close together, because Meow restarts for an update.
    is_restarting: bool,
}

impl<E: Engine> Profile<E> {
    /// Has to happen before the first window opens. Returns the installed websites that return with it.
    pub(super) fn read_last_time(&mut self) -> Vec<AppId> {
        let (mut session, closed, visits, apps, accounts) = self.data.saved.take();
        self.restore_accounts(accounts);
        self.end_last_visits(visits);
        self.memory.closed = closed;
        if !self.is_temporary() {
            let file = self.data.folder.session();
            self.memory.writer = Some(Writer::new(file, "open tabs"));
        }
        let tabs = session.windows.iter().flat_map(|window| &window.tabs);
        self.last_key = tabs.map(|tab| tab.key).max().unwrap_or_default();
        self.apps.installed = apps;
        self.restore_entries();
        let returning = take(&mut session.apps);
        self.memory.last_time = Some(session);
        returning
    }

    /// Opens the first window with the tabs of the last time, and these addresses in front of them. If there
    /// are none, a page opened the window and adds itself.
    pub(super) fn open_first_window(
        &mut self,
        session: Session,
        addresses: Option<&[String]>,
    ) -> WindowId {
        let continues = self.data.settings.get().tabs.start == StartTabs::Continue;
        let continues = continues || session.is_restarting;
        let mut windows = session.windows;
        let first = addresses.and_then(<[_]>::first);
        if let Some(address) = first.filter(|_| continues) {
            self.bring_to_front(&mut windows, address);
        }
        let mut windows = windows.into_iter();
        let mut first = windows.next().unwrap_or_default();
        if !continues {
            let place = first.place.take();
            for window in iter::once(first).chain(windows.by_ref()) {
                self.remember_window(window);
            }
            first = SavedWindow {
                place,
                ..SavedWindow::default()
            };
        }
        self.memory.restoring = windows.collect();
        self.forget_old_tabs();
        self.restore_window(first, addresses)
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

    fn restore_window(&mut self, saved: SavedWindow, addresses: Option<&[String]>) -> WindowId {
        let (content, place) = (WindowContent::Browser, saved.place);
        let id = self.engine().open_window(self.id(), content, place.clone());
        self.windows.push(Window {
            place,
            ..Window::new(id)
        });
        let active = saved.tabs.get(saved.active).map(|tab| tab.key);
        let mut shown = None;
        for tab in saved.tabs {
            let key = tab.key;
            let tab = tab.open(self.engine().next_tab_id());
            if active == Some(key) {
                shown = Some(tab.id());
            }
            self.put(id, tab, Place::End);
        }
        self.arrange(id);
        if addresses.is_some_and(<[_]>::is_empty) {
            let first = self.window(id).and_then(|window| window.tabs.ids().next());
            match shown.or(first) {
                Some(tab) => self.activate(tab),
                None => self.open_new_tab_page(id),
            }
        }
        for (index, address) in addresses.into_iter().flatten().enumerate() {
            let wanted = self.wanted(address);
            match wanted.and_then(|wanted| self.find_open(&wanted, None, None)) {
                Some(open) if index == 0 => self.activate(open),
                Some(_) => {}
                None => drop(self.open_tab(id, address, Place::End, index == 0)),
            }
        }
        self.expect_pinned_tabs(id);
        id
    }

    /// Called once a window is visible. The other ones follow the first, which stays in front.
    pub(super) fn continue_restoring(&mut self, shown: WindowId) {
        for window in take(&mut self.memory.restoring) {
            let id = self.restore_window(window, Some(&[]));
            if let Some(window) = self.window_mut(id) {
                window.behind = Some(shown);
            }
        }
        if let Some(front) = self.window(shown).and_then(|window| window.behind) {
            self.engine().focus_window(front);
        }
    }

    pub(super) fn close_window(&mut self, id: WindowId) {
        if self.leave_all_anyway(id) {
            return;
        }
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
        self.memory.left_apps.clear();
        let windows: Vec<_> = self.windows.iter().map(|window| window.id).collect();
        for window in windows {
            self.close_window(window);
        }
    }

    /// Meow does not restart after all.
    pub(crate) fn abandon_restart(&mut self) {
        self.memory.is_restarting = false;
        self.memory.left_apps.clear();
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
        self.arrange(id);
        self.load_pinned_tabs();
    }

    pub(super) fn forget_window(&mut self, id: WindowId) {
        let Some(position) = self.windows.iter().position(|window| window.id == id) else {
            return;
        };
        let window = self.windows.remove(position);
        self.forget_drag_with(id);
        if let Some(app) = window.app {
            if let Some(place) = &window.place {
                self.apps.installed.set_place(&app, place);
            }
            if self.memory.is_restarting {
                self.memory.left_apps.push(app);
            }
            return;
        }
        let saved = window.closing.clone();
        let saved = saved.unwrap_or_else(|| self.describe_window(&window));
        let now = self.now();
        let is_recent = |at: u64| now.0.saturating_sub(at) < LEAVING_MILLISECONDS;
        if !self.memory.is_restarting {
            self.memory.left.retain(|(at, _)| is_recent(*at));
            if self.browser_windows().next().is_some() {
                self.remember_window(saved.clone());
                self.save_closed_tabs();
            }
        }
        self.memory.left.push((now.0, saved));
        if self.browser_windows().next().is_none() {
            self.reopen_left_windows();
            self.finish_accounts();
            // An app may keep the profile open.
            self.memory.last_time = Some(Session {
                windows: self.describe_windows(),
                ..Session::default()
            });
            self.memory.left.clear();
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

    /// Windows that closed lately do not come back with the next start.
    pub(super) fn forget_left_windows(&mut self) {
        self.memory.left.clear();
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

    pub(super) fn set_tab_settings(&mut self, tabs: TabSettings) {
        self.data
            .settings
            .update(|settings| settings.tabs = tabs.clone());
        self.forget_old_tabs();
        self.save_closed_tabs();
        self.emit_to_all(&UiEvent::TabSettingsChanged { settings: tabs });
        self.arrange_all();
    }
}
