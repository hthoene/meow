//! Gathers tabs that nobody uses and offers to bring closed ones back. A module decides which ones and when.

use std::mem::take;

use meow_module_api::{Event, EventKind, tabs::Timestamp};
use meow_ui_protocol::{ClosedTabId, EntryName, TabId, UiCommand, UiEvent};

use super::{Profile, unused::Candidate};
use crate::{WindowId, engine::Engine, tabs::OpenTab};

const MILLISECONDS_PER_MINUTE: u64 = 60_000;

#[derive(Default)]
pub(super) struct Tidying {
    /// Windows whose tab bar the user is about to use.
    pub(super) busy: Vec<WindowId>,
    /// What waits for that to end.
    gatherings: Vec<Gathering>,
    /// Tabs that close or fall asleep unless they are in use.
    pub(super) candidates: Vec<Candidate>,
    /// While tabs close together: how long the notice about it stays.
    pub(super) notice_minutes: Option<u32>,
    /// What the last round closed, in this order.
    pub(super) closed: Vec<ClosedTabId>,
    /// When the modules last heard that the user is active.
    reported_use: Timestamp,
}

struct Gathering {
    tabs: Vec<TabId>,
    name: Option<EntryName>,
    since: Timestamp,
}

impl<E: Engine> Profile<E> {
    /// Tells the modules that the user is there, but not all the time.
    pub(super) fn note_use(&mut self) {
        let now = self.now();
        let before = self.tidying.reported_use;
        if now.0.saturating_sub(before.0) >= MILLISECONDS_PER_MINUTE
            && self.data.modules.wants(EventKind::UserActive)
        {
            self.tidying.reported_use = now;
            self.data.modules.publish(&Event::UserActive(now));
        }
    }

    /// The interface sends some commands by itself.
    pub(super) fn note_command(&mut self, command: &UiCommand) {
        if is_use(command) {
            self.note_use();
        }
    }

    pub(super) fn set_tab_bar_busy(&mut self, window: WindowId, busy: bool) {
        self.tidying.busy.retain(|known| *known != window);
        if busy {
            self.tidying.busy.push(window);
        } else if self.tidying.busy.is_empty() {
            for Gathering { tabs, name, since } in take(&mut self.tidying.gatherings) {
                self.gather_now(&tabs, name.as_ref(), since);
            }
            self.continue_tidying();
        }
    }

    pub(crate) fn gather(&mut self, tabs: Vec<TabId>, name: Option<EntryName>) {
        let since = self.now();
        if self.tidying.busy.is_empty() {
            self.gather_now(&tabs, name.as_ref(), since);
        } else {
            let gathering = Gathering { tabs, name, since };
            self.tidying.gatherings.push(gathering);
        }
    }

    fn gather_now(&mut self, tabs: &[TabId], name: Option<&EntryName>, since: Timestamp) {
        let gathers = name.is_some();
        let windows: Vec<_> = self.windows.iter().map(|window| window.id).collect();
        for id in windows {
            let is_meant = |tab: &OpenTab| {
                tabs.contains(&tab.id()) && (!gathers || self.can_gather(tab, since))
            };
            let window = self.window(id);
            let meant = window.iter().flat_map(|window| window.tabs.all());
            let meant: Vec<_> = meant.filter(|tab| is_meant(tab)).map(OpenTab::id).collect();
            self.set_gathered(id, &meant, name);
            self.settle_gathered(id);
        }
    }

    fn can_gather(&self, tab: &OpenTab, since: Timestamp) -> bool {
        !tab.shown.url.is_empty() && !tab.shown.pinned && self.is_unused_since(tab.id(), since)
    }

    /// Puts tabs back into the bar that must not be gathered any more. While tabs close together, the last
    /// one of an entry has to keep its place there, so that all of them can return to it.
    pub(super) fn settle_gathered(&mut self, id: WindowId) {
        let keeps_single = self.tidying.candidates.iter().any(Candidate::is_leaving);
        let window = self.window(id);
        let wrong = window.map(|window| window.tabs.wrongly_gathered(keeps_single));
        self.set_gathered(id, &wrong.unwrap_or_default(), None);
    }

    fn settle_all(&mut self) {
        let windows: Vec<_> = self.windows.iter().map(|window| window.id).collect();
        for window in windows {
            self.settle_gathered(window);
        }
    }

    fn set_gathered(&mut self, id: WindowId, tabs: &[TabId], name: Option<&EntryName>) {
        let window = self.window_mut(id);
        let changed = window.map(|window| window.tabs.gather(tabs, name));
        let Some(ids) = changed.filter(|changed| !changed.is_empty()) else {
            return;
        };
        self.data.modules.tabs().gather(&ids, name);
        let name = name.cloned();
        self.emit(id, &UiEvent::TabsGathered { ids, name });
        self.remember_tabs();
    }

    /// Tells the user once the last tab of the round is gone.
    pub(super) fn finish_closing(&mut self) {
        if self.tidying.candidates.iter().any(Candidate::closes) {
            return;
        }
        let Some(minutes) = self.tidying.notice_minutes.take() else {
            return;
        };
        self.settle_all();
        if !self.tidying.closed.is_empty() {
            self.show_tidied(minutes);
        }
    }

    fn show_tidied(&self, minutes: u32) {
        let count = u32::try_from(self.tidying.closed.len()).unwrap_or(u32::MAX);
        self.emit_to_all(&UiEvent::TabsTidied { count, minutes });
    }

    /// Brings back what the last round closed. They count as used, so that they stay for a while.
    pub(super) fn return_tidied(&mut self, window: WindowId) {
        let now = self.now();
        // The place of each one depends on those that were still open.
        for closed in take(&mut self.tidying.closed).into_iter().rev() {
            if let Some((mut tab, place)) = self.memory.closed.take(Some(closed)) {
                tab.last_used = now;
                self.bring_back(window, tab, place, false);
            }
        }
        self.save_closed_tabs();
        self.settle_all();
        self.show_tidied(0);
    }

    pub(super) fn forget_bar(&mut self, window: WindowId) {
        self.set_tab_bar_busy(window, false);
    }
}

fn is_use(command: &UiCommand) -> bool {
    !matches!(
        command,
        UiCommand::Ready
            | UiCommand::Resized { .. }
            | UiCommand::DescribeTabMenu { .. }
            | UiCommand::DescribeWarning { .. }
            | UiCommand::SetTabBarBusy { busy: false }
    )
}
