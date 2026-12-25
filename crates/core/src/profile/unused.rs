//! Closes tabs that nobody uses or puts them to sleep. A module decides which ones and when, this part keeps
//! what the user still needs.

use std::mem::take;

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{ClosedTabId, TabId, TabMedia};

use super::Profile;
use crate::{Storage, engine::Engine, tabs::OpenTab};

/// More questions at once would slow down the page that the user looks at.
const QUESTIONS_AT_ONCE: usize = 4;

/// A tab that closes or falls asleep unless it is in use.
#[derive(Clone, Copy)]
pub(super) struct Candidate {
    tab: TabId,
    aim: Aim,
    step: Step,
    /// When the module decided about it.
    since: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Aim {
    Close,
    Sleep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Waiting,
    /// The engine finds out whether the tab is in use.
    Asked,
    Unused,
    /// It is about to close.
    Leaving,
}

impl Candidate {
    pub(super) fn is_leaving(&self) -> bool {
        self.step == Step::Leaving
    }

    pub(super) fn closes(&self) -> bool {
        self.aim == Aim::Close
    }
}

impl<E: Engine> Profile<E> {
    /// Closes those of the tabs that are not in use, unless others are still about to close.
    pub(crate) fn close_unused(&mut self, tabs: &[TabId], notice_minutes: u32) {
        if self.tidying.notice_minutes.is_some() {
            return;
        }
        self.tidying.closed.clear();
        self.tidying.notice_minutes = Some(notice_minutes);
        self.consider(tabs, Aim::Close);
    }

    /// Ends the page of a tab unless it is in use. Those in the second storage stay awake, because Chromium
    /// hides them from the page that could do it.
    pub(crate) fn sleep(&mut self, tab: TabId) {
        if self.storage_of(tab) == Storage::Accounts {
            return;
        }
        let is_known = |known: &Candidate| known.tab == tab && known.aim == Aim::Sleep;
        if !self.tidying.candidates.iter().any(is_known) {
            self.consider(&[tab], Aim::Sleep);
        }
    }

    fn consider(&mut self, tabs: &[TabId], aim: Aim) {
        let since = self.now();
        let candidates = tabs.iter().map(|tab| Candidate {
            tab: *tab,
            aim,
            step: Step::Waiting,
            since,
        });
        self.tidying.candidates.extend(candidates);
        self.continue_tidying();
    }

    /// Asks about all tabs first. Then those that close do so together, so that the bar moves only once, and
    /// the engine can put the others to sleep in one go.
    pub(super) fn continue_tidying(&mut self) {
        if !self.tidying.busy.is_empty() {
            // What is known now can be wrong later.
            for candidate in &mut self.tidying.candidates {
                if candidate.step == Step::Unused {
                    candidate.step = Step::Waiting;
                }
            }
            return;
        }
        self.leave_out_used_tabs();
        self.ask_next();
        for tab in self.take_unused(Aim::Sleep) {
            self.engine().sleep_tab(tab);
        }
        for tab in self.take_unused(Aim::Close) {
            self.close_unused_tab(tab);
        }
        self.finish_closing();
    }

    fn leave_out_used_tabs(&mut self) {
        let mut candidates = take(&mut self.tidying.candidates);
        candidates.retain(|candidate| candidate.is_leaving() || self.can_tidy(candidate));
        self.tidying.candidates = candidates;
    }

    fn can_tidy(&self, candidate: &Candidate) -> bool {
        let is_possible = self
            .tab(candidate.tab)
            .is_some_and(|tab| match candidate.aim {
                Aim::Close => !tab.shown.pinned,
                Aim::Sleep => !tab.shown.asleep,
            });
        is_possible && self.is_unused_since(candidate.tab, candidate.since)
    }

    /// Whether the user left the tab alone since then and does not see it.
    pub(super) fn is_unused_since(&self, id: TabId, since: Timestamp) -> bool {
        let window = self.window_of(id).and_then(|window| self.window(window));
        window.is_some_and(|window| {
            let is_free = |tab: &OpenTab| !tab.shown.loading && tab.last_used() <= since;
            window.closing.is_none()
                && window.tabs.active() != Some(id)
                && window.tabs.get(id).is_some_and(is_free)
        })
    }

    fn ask_next(&mut self) {
        let mut candidates = take(&mut self.tidying.candidates);
        let asked = candidates.iter().filter(|one| one.step == Step::Asked);
        let mut open_questions = asked.count();
        let waiting = candidates.iter_mut();
        for candidate in waiting.filter(|one| one.step == Step::Waiting) {
            if self.is_asleep(candidate.tab) {
                candidate.step = Step::Unused;
            } else if open_questions < QUESTIONS_AT_ONCE {
                open_questions += 1;
                candidate.step = Step::Asked;
                self.engine().ask_if_unused(candidate.tab);
            }
        }
        self.tidying.candidates = candidates;
    }

    /// The tabs with this aim once the engine told about each one. Those that close stay until they are gone.
    fn take_unused(&mut self, aim: Aim) -> Vec<TabId> {
        let candidates = &mut self.tidying.candidates;
        let is_open =
            |one: &Candidate| one.aim == aim && matches!(one.step, Step::Waiting | Step::Asked);
        if candidates.iter().any(is_open) {
            return Vec::new();
        }
        let mut unused = Vec::new();
        for candidate in candidates.iter_mut() {
            if candidate.aim == aim && candidate.step == Step::Unused {
                candidate.step = Step::Leaving;
                unused.push(candidate.tab);
            }
        }
        candidates.retain(|candidate| candidate.aim != Aim::Sleep || !candidate.is_leaving());
        unused
    }

    fn close_unused_tab(&mut self, tab: TabId) {
        if self.is_in_engine(tab) {
            self.engine().close_quietly(tab);
        } else {
            self.close(tab);
        }
    }

    /// The engine found out whether the user still needs the tab.
    pub(super) fn learn_use(&mut self, tab: TabId, is_used: bool) {
        if is_used {
            self.keep_open(tab);
            return;
        }
        for candidate in &mut self.tidying.candidates {
            if candidate.tab == tab && candidate.step == Step::Asked {
                candidate.step = Step::Unused;
            }
        }
        self.continue_tidying();
    }

    pub(super) fn keep_open(&mut self, tab: TabId) {
        self.tidying.candidates.retain(|known| known.tab != tab);
        self.continue_tidying();
    }

    /// The user pinned the tab. What a module decided before no longer counts.
    pub(super) fn leave_alone(&mut self, tab: TabId) {
        let candidates = &mut self.tidying.candidates;
        candidates.retain(|known| known.tab != tab || known.is_leaving());
        self.continue_tidying();
    }

    fn lose_page(&mut self, tab: TabId) {
        self.update_tab(tab, |tab| {
            tab.asleep = true;
            tab.loading = false;
            // It stays muted for the page that comes next.
            tab.media = TabMedia {
                muted: tab.media.muted,
                ..TabMedia::default()
            };
        });
        self.follow_visit(tab, None);
    }

    /// The engine does not know the tab any more, so nothing is left of its page.
    pub(super) fn forget_page_of(&mut self, id: TabId) {
        if let Some(tab) = self.tab_mut(id) {
            tab.is_in_engine = false;
            tab.search.is_open = false;
        }
        self.lose_page(id);
        self.update_tab(id, |tab| {
            tab.can_go_back = false;
            tab.can_go_forward = false;
            tab.connection = None;
            tab.unresponsive = false;
            tab.blocked_popups.clear();
        });
        self.stop_waiting_for(id);
    }

    /// The page of a tab is gone. It loads again when the tab is shown.
    pub(super) fn fall_asleep(&mut self, tab: TabId) {
        self.lose_page(tab);
        // The user was faster.
        let window = self.window_of(tab).and_then(|window| self.window(window));
        if window.is_some_and(|window| window.tabs.active() == Some(tab)) {
            self.load(tab);
        }
    }

    /// A tab is gone. `closed` is what can bring it back.
    pub(super) fn count_closed(&mut self, tab: TabId, closed: Option<ClosedTabId>) {
        let is_same = |known: &mut Candidate| known.tab == tab;
        let gone = self.tidying.candidates.extract_if(.., is_same);
        let steps: Vec<_> = gone.map(|candidate| candidate.step).collect();
        if steps.contains(&Step::Leaving) {
            self.tidying.closed.extend(closed);
            self.finish_closing();
        } else if !steps.is_empty() {
            self.continue_tidying();
        }
    }
}
