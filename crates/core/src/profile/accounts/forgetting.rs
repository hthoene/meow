//! Removes what is stored about accounts.

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::AccountId;

use super::{
    Profile,
    operation::{Goal, Stage},
};
use crate::{
    accounts::{AccountList, vault::Request},
    engine::Engine,
};

impl<E: Engine> Profile<E> {
    /// The website uses the first account in all tabs of this one.
    pub(super) fn remove_account(&mut self, account: AccountId) {
        if !self.accounts.list.is_other(account) {
            return;
        }
        self.stop_wish_for(account);
        self.change_accounts(|list| list.remove(account));
        self.want(Goal::Forget {
            accounts: vec![account],
            is_clearing: false,
        });
        self.show_accounts();
    }

    fn stop_wish_for(&mut self, account: AccountId) {
        let current = self.accounts.current.as_ref();
        let is_about = |wish: &super::Wish| wish.account == account;
        if current.is_some_and(|it| it.can_stop() && it.wish().is_some_and(is_about)) {
            self.give_up();
        }
    }

    /// Signs the user out of all other accounts that they used since then. Returns whether there are any. It
    /// ends with `finish_clearing_accounts`.
    pub(in crate::profile) fn clear_accounts(&mut self, since: Timestamp) -> bool {
        let mut accounts = self.accounts.list.used_since(since);
        if since == Timestamp(0) && self.accounts.list.has_lost() {
            accounts.extend(self.change_accounts(AccountList::give_up_lost));
        }
        // Those are in use now.
        accounts.extend(self.accounts.owners.values());
        accounts.sort_unstable();
        accounts.dedup();
        let has_any = !accounts.is_empty();
        if has_any {
            self.want(Goal::Forget {
                accounts,
                is_clearing: true,
            });
        }
        has_any
    }

    fn forgotten(&self) -> Vec<AccountId> {
        match self.accounts.current.as_ref().map(|it| &it.goal) {
            Some(Goal::Forget { accounts, .. }) => accounts.clone(),
            _ => Vec::new(),
        }
    }

    pub(super) fn begin_forgetting(&mut self, goal: Goal) {
        self.start_operation(goal, Stage::Forgetting);
        let forgotten = self.forgotten();
        let kept = self.accounts.list.stored();
        let kept = kept
            .filter(|account| !forgotten.contains(account))
            .collect();
        self.ask_vault(Stage::Forgetting, Request::Keep(kept));
    }

    pub(super) fn unload_forgotten(&mut self) {
        let forgotten = self.forgotten();
        let tabs = self.tabs_with(|tab| {
            tab.is_in_engine && tab.account.is_some_and(|it| forgotten.contains(&it))
        });
        self.unload(&tabs, Stage::Unloading);
    }

    pub(super) fn remove_forgotten(&mut self) {
        let forgotten = self.forgotten();
        let owners = &self.accounts.owners;
        let kept = owners
            .iter()
            .filter(|(_, owner)| !forgotten.contains(owner));
        let kept: Vec<_> = kept.map(|(domain, _)| domain.clone()).collect();
        if kept.len() == owners.len() {
            return self.finish_forgetting();
        }
        if kept.is_empty() {
            self.engine().drop_accounts(self.id());
            return self.finish_forgetting();
        }
        self.enter_stage(Stage::Replacing);
        self.engine().replace_accounts(self.id(), kept, Vec::new());
    }

    pub(super) fn finish_forgetting(&mut self) {
        let forgotten = self.forgotten();
        let owners = &mut self.accounts.owners;
        owners.retain(|_, owner| !forgotten.contains(owner));
        self.finish_operation();
    }

    /// Tabs without an account in the second storage use that of the profile.
    pub(super) fn release_removed_accounts(&mut self) {
        let list = &self.accounts.list;
        let is_gone = |account: AccountId| !list.is_other(account);
        let tabs = self.tabs_with(|tab| !tab.is_in_engine && tab.account.is_some_and(is_gone));
        for tab in tabs {
            if let Some(tab) = self.tab_mut(tab) {
                tab.account = None;
            }
            self.remember_tabs();
        }
    }
}
