//! Notices when the user is there and offers to bring back tabs that a module closed.

use std::mem::take;

use meow_module_api::{Event, EventKind, tabs::Timestamp};
use meow_ui_protocol::{
    BrowsingDataCommand, ClosedTabId, HistoryCommand, TransferCommand, UiCommand, UiEvent,
};

use super::{Profile, unused::Candidate};
use crate::{WindowId, engine::Engine};

const MILLISECONDS_PER_MINUTE: u64 = 60_000;

#[derive(Default)]
pub(super) struct Tidying {
    /// Windows whose tab bar the user is about to use.
    pub(super) busy: Vec<WindowId>,
    /// Tabs that close or fall asleep unless they are in use.
    pub(super) candidates: Vec<Candidate>,
    /// While tabs close together: how long the notice about it stays.
    pub(super) notice_minutes: Option<u32>,
    /// What the last round closed, in this order.
    pub(super) closed: Vec<ClosedTabId>,
    /// When the modules last heard that the user is active.
    reported_use: Timestamp,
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
        } else {
            self.arrange(window);
            if self.tidying.busy.is_empty() {
                self.continue_tidying();
            }
        }
    }

    /// Tells the user once the last tab of the round is gone.
    pub(super) fn finish_closing(&mut self) {
        if self.tidying.candidates.iter().any(Candidate::closes) {
            return;
        }
        let Some(minutes) = self.tidying.notice_minutes.take() else {
            return;
        };
        self.arrange_all();
        if !self.tidying.closed.is_empty() {
            self.show_tidied(minutes);
        }
    }

    fn show_tidied(&self, minutes: u32) {
        let count = u32::try_from(self.tidying.closed.len()).unwrap_or(u32::MAX);
        self.emit_to_all(&UiEvent::TabsTidied { count, minutes });
    }

    /// Takes back the offer to bring back what the last round closed.
    pub(super) fn forget_tidied(&mut self) {
        if !take(&mut self.tidying.closed).is_empty() {
            self.show_tidied(0);
        }
    }

    /// Brings back what the last round closed. They count as used, so that they stay for a while.
    pub(super) fn return_tidied(&mut self, window: WindowId) {
        let now = self.now();
        // The place of each one depends on those that were still open.
        for closed in take(&mut self.tidying.closed).into_iter().rev() {
            if let Some((mut tab, place)) = self.memory.closed.take(Some(closed)) {
                tab.last_used = now;
                self.bring_back(window, tab, place);
            }
        }
        self.save_closed_tabs();
        self.arrange_all();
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
            | UiCommand::Transfer {
                command: TransferCommand::DescribeImage
            }
            | UiCommand::DescribeWarning { .. }
            | UiCommand::ShowQuestion { focus: false, .. }
            | UiCommand::SetTabBarBusy { busy: false }
            | UiCommand::History {
                command: HistoryCommand::Find(_)
            }
            | UiCommand::BrowsingData {
                command: BrowsingDataCommand::CountPages { .. } | BrowsingDataCommand::MeasureCache
            }
    )
}
