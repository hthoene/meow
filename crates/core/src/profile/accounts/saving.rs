//! Saves regularly what websites change in the second storage, which only exists in memory.

use std::time::Duration;

use super::{
    Profile,
    operation::{Goal, Operation, Stage},
};
use crate::{
    Extent, WebsiteData,
    engine::{Engine, Reminder},
};

const INTERVAL: Duration = Duration::from_secs(30);
/// Websites with a lot of data are saved less often, so that this does not become their main occupation.
const BYTES_PER_SECOND: usize = 100_000;

#[derive(Default)]
pub(super) struct Saving {
    is_expected: bool,
    /// How much it was the last time.
    size: usize,
    /// Whether something was read that did not reach the disk.
    pub(super) has_failed: bool,
}

impl<E: Engine> Profile<E> {
    /// Saves again after a while if pages can change something.
    pub(super) fn expect_saving(&mut self) {
        let can_change = || {
            !self
                .tabs_with(|tab| tab.is_in_engine && tab.account.is_some())
                .is_empty()
        };
        if self.accounts.saving.is_expected || !can_change() {
            return;
        }
        self.accounts.saving.is_expected = true;
        let seconds = self.accounts.saving.size / BYTES_PER_SECOND;
        let extra = Duration::from_secs(u64::try_from(seconds).unwrap_or_default());
        self.engine()
            .remind(self.id(), Reminder::SaveAccounts, INTERVAL + extra);
    }

    pub(in crate::profile) fn save_accounts(&mut self) {
        self.accounts.saving.is_expected = false;
        self.want(Goal::Save);
    }

    pub(super) fn begin_saving(&mut self) {
        let domains: Vec<_> = self.accounts.owners.keys().cloned().collect();
        if domains.is_empty() {
            return;
        }
        self.start_operation(Goal::Save, Stage::Reading);
        let extent = if std::mem::take(&mut self.accounts.saving.has_failed) {
            Extent::Unsaved
        } else {
            Extent::Changes
        };
        self.engine().read_accounts(self.id(), domains, extent);
    }

    /// This is about to be saved.
    pub(super) fn note_saving(&mut self, data: &[WebsiteData], is_everything: bool) {
        self.accounts.saving.size = data.iter().map(|data| data.content.len()).sum();
        let now = self.now();
        let mut owners: Vec<_> = data
            .iter()
            .filter_map(|data| {
                let owner = self.accounts.owners.get(&data.domain)?;
                Some((*owner, data.is_incomplete))
            })
            .collect();
        // One website that is incomplete is enough.
        owners.sort_unstable();
        owners.reverse();
        owners.dedup_by_key(|(owner, _)| *owner);
        self.change_accounts(|list| {
            for (owner, is_incomplete) in owners {
                list.use_at(owner, now);
                if is_everything || is_incomplete {
                    list.set_incomplete(owner, is_incomplete);
                }
            }
        });
    }

    /// The last window has closed. The profile stays until this is done.
    pub(in crate::profile) fn finish_accounts(&mut self) {
        let is_idle = self.accounts.current.is_none() && self.accounts.waiting.is_empty();
        if self.is_deleted || self.accounts.owners.is_empty() && is_idle {
            return;
        }
        self.accounts.is_finishing = true;
        let waiting = &mut self.accounts.waiting;
        waiting.retain(|goal| matches!(goal, Goal::Forget { .. }));
        waiting.push_back(Goal::Save);
        if self
            .accounts
            .current
            .as_ref()
            .is_some_and(Operation::can_stop)
        {
            self.give_up();
        }
        self.start_next();
    }
}
