//! Gathers and closes tabs that nobody uses. A module decides which ones and when, this part keeps what the
//! user still needs.

use std::mem::take;

use meow_module_api::{Event, EventKind, tabs::Timestamp};
use meow_ui_protocol::{ClosedTabId, EntryName, TabId, UiCommand, UiEvent};

use super::Profile;
use crate::{WindowId, engine::Engine, tabs::OpenTab};

const MILLISECONDS_PER_MINUTE: u64 = 60_000;
/// More questions at once would slow down the page that the user looks at.
const QUESTIONS_AT_ONCE: usize = 4;

#[derive(Default)]
pub(super) struct Tidying {
    /// Windows whose tab bar the user is about to use.
    busy: Vec<WindowId>,
    /// What waits for that to end.
    gatherings: Vec<Gathering>,
    closing: Option<Closing>,
    /// What the last round closed, in this order.
    closed: Vec<ClosedTabId>,
    /// When the modules last heard that the user is active.
    reported_use: Timestamp,
}

struct Gathering {
    tabs: Vec<TabId>,
    name: Option<EntryName>,
    since: Timestamp,
}

/// A round of tabs that close together.
struct Closing {
    tabs: Vec<(TabId, Step)>,
    since: Timestamp,
    notice_minutes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Waiting,
    /// The engine finds out whether the tab is in use.
    Asked,
    Unused,
    Leaving,
}

impl Closing {
    fn set(&mut self, id: TabId, step: Step) {
        if let Some((_, current)) = self.tabs.iter_mut().find(|(tab, _)| *tab == id) {
            *current = step;
        }
    }

    fn at(&self, step: Step) -> Vec<TabId> {
        let tabs = self.tabs.iter().filter(|(_, current)| *current == step);
        tabs.map(|(id, _)| *id).collect()
    }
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
            self.continue_closing();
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
                tabs.contains(&tab.id())
                    && (!gathers || !tab.shown.url.is_empty() && self.can_tidy(tab.id(), since))
            };
            let window = self.window(id);
            let meant = window.iter().flat_map(|window| window.tabs.all());
            let meant: Vec<_> = meant.filter(|tab| is_meant(tab)).map(OpenTab::id).collect();
            self.set_gathered(id, &meant, name);
            self.settle_gathered(id);
        }
    }

    /// Puts tabs back into the bar that must not be gathered any more. While tabs close together, the last
    /// one of an entry has to keep its place there, so that all of them can return to it.
    pub(super) fn settle_gathered(&mut self, id: WindowId) {
        let is_leaving = |closing: &Closing| !closing.at(Step::Leaving).is_empty();
        let keeps_single = self.tidying.closing.as_ref().is_some_and(is_leaving);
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

    /// Whether the user left the tab alone since then and does not see it.
    fn can_tidy(&self, id: TabId, since: Timestamp) -> bool {
        let window = self.window_of(id).and_then(|window| self.window(window));
        window.is_some_and(|window| {
            let is_free =
                |tab: &OpenTab| !tab.shown.pinned && !tab.shown.loading && tab.last_used <= since;
            window.closing.is_none()
                && window.tabs.active() != Some(id)
                && window.tabs.get(id).is_some_and(is_free)
        })
    }

    /// Closes those of the tabs that are not in use, unless a round is still running.
    pub(crate) fn close_unused(&mut self, tabs: &[TabId], notice_minutes: u32) {
        if self.tidying.closing.is_some() {
            return;
        }
        self.tidying.closed.clear();
        let waiting = tabs.iter().map(|tab| (*tab, Step::Waiting));
        self.tidying.closing = Some(Closing {
            tabs: waiting.collect(),
            since: self.now(),
            notice_minutes,
        });
        self.continue_closing();
    }

    /// Asks about all tabs first and closes them together, so that the bar moves only once.
    fn continue_closing(&mut self) {
        let is_busy = !self.tidying.busy.is_empty();
        let Some(closing) = &mut self.tidying.closing else {
            return;
        };
        if is_busy {
            // What is known now can be wrong later.
            for tab in closing.at(Step::Unused) {
                closing.set(tab, Step::Waiting);
            }
            return;
        }
        self.leave_out_used_tabs();
        self.ask_next();
        let Some(closing) = &self.tidying.closing else {
            return;
        };
        if closing.at(Step::Waiting).is_empty() && closing.at(Step::Asked).is_empty() {
            for tab in closing.at(Step::Unused) {
                self.close_unused_tab(tab);
            }
            self.finish_closing();
        }
    }

    fn leave_out_used_tabs(&mut self) {
        let Some(mut closing) = self.tidying.closing.take() else {
            return;
        };
        closing
            .tabs
            .retain(|(tab, step)| *step == Step::Leaving || self.can_tidy(*tab, closing.since));
        self.tidying.closing = Some(closing);
    }

    fn ask_next(&mut self) {
        let Some(mut closing) = self.tidying.closing.take() else {
            return;
        };
        let mut open_questions = closing.at(Step::Asked).len();
        for tab in closing.at(Step::Waiting) {
            if self.is_asleep(tab) {
                closing.set(tab, Step::Unused);
            } else if open_questions < QUESTIONS_AT_ONCE {
                open_questions += 1;
                closing.set(tab, Step::Asked);
                self.engine().ask_if_unused(tab);
            }
        }
        self.tidying.closing = Some(closing);
    }

    fn close_unused_tab(&mut self, tab: TabId) {
        if let Some(closing) = &mut self.tidying.closing {
            closing.set(tab, Step::Leaving);
        }
        if self.is_asleep(tab) {
            self.close(tab);
        } else {
            self.engine().close_quietly(tab);
        }
    }

    /// The engine found out whether the user still needs the tab.
    pub(super) fn learn_use(&mut self, tab: TabId, is_used: bool) {
        if is_used {
            self.keep_open(tab);
        } else {
            if let Some(closing) = &mut self.tidying.closing {
                closing.set(tab, Step::Unused);
            }
            self.continue_closing();
        }
    }

    pub(super) fn keep_open(&mut self, tab: TabId) {
        if let Some(closing) = &mut self.tidying.closing {
            closing.tabs.retain(|(known, _)| *known != tab);
        }
        self.continue_closing();
    }

    /// A tab is gone. `closed` is what can bring it back.
    pub(super) fn count_closed(&mut self, tab: TabId, closed: Option<ClosedTabId>) {
        let Some(closing) = &mut self.tidying.closing else {
            return;
        };
        let Some(position) = closing.tabs.iter().position(|(known, _)| *known == tab) else {
            return;
        };
        let (_, step) = closing.tabs.remove(position);
        if step == Step::Leaving {
            self.tidying.closed.extend(closed);
            self.finish_closing();
        } else {
            self.continue_closing();
        }
    }

    /// Tells the user once the last tab of the round is gone.
    fn finish_closing(&mut self) {
        let is_over = |closing: &mut Closing| closing.tabs.is_empty();
        let Some(closing) = self.tidying.closing.take_if(is_over) else {
            return;
        };
        self.settle_all();
        if !self.tidying.closed.is_empty() {
            self.show_tidied(closing.notice_minutes);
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
