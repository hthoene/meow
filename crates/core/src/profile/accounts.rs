//! Several accounts on one website.
//!
//! The first account of a website shares the storage of the profile. All others share a second one, in which
//! every website has a place for one of them. [`operation`] changes which one that is.

mod commands;
mod forgetting;
mod links;
mod operation;
mod pages;
mod saving;
mod steps;

use std::collections::{BTreeMap, VecDeque};

use meow_ui_protocol::{AccountId, TabAccount, TabId};

use self::{
    operation::{Goal, Operation, Wish},
    saving::Saving,
};
use super::Profile;
use crate::{
    Domain, Storage,
    accounts::{
        AccountList,
        vault::{Request, Vault},
    },
    engine::Engine,
    tabs::OpenTab,
    writer::Writer,
};

/// What a profile knows about accounts.
#[derive(Default)]
pub(super) struct ProfileAccounts {
    pub(super) list: AccountList,
    /// Whether the list is there but nobody can read it now.
    is_unreadable: bool,
    /// None as long as there is nothing to store.
    writer: Option<Writer<AccountList>>,
    vault: Option<Vault>,
    /// Whose data the second storage has.
    owners: BTreeMap<Domain, AccountId>,
    current: Option<Operation>,
    /// What comes after that.
    waiting: VecDeque<Goal>,
    /// Counts the steps of all operations. Answers have the number of the step that asked.
    last_step: u32,
    /// Tabs that load again as soon as the engine has forgotten them.
    returning: Vec<TabId>,
    saving: Saving,
    /// Whether the profile only waits until the last changes are saved.
    is_finishing: bool,
}

impl ProfileAccounts {
    /// The account that the tab is about to use.
    fn wish_for(&self, tab: TabId) -> Option<&Wish> {
        let wish = self.current.as_ref()?.wish()?;
        (wish.tab == tab).then_some(wish)
    }

    fn is_placed(&self, account: AccountId) -> bool {
        self.list
            .website_of(account)
            .is_some_and(|website| self.owners.get(&website.domain) == Some(&account))
    }

    /// Whether the account knows the website of this address, or is about to.
    fn covers(&self, account: AccountId, address: &str) -> bool {
        let Some(domain) = Domain::of(address) else {
            return false;
        };
        let website = self.list.website_of(account);
        if website.is_some_and(|website| website.domain == domain) {
            return true;
        }
        match self.owners.get(&domain) {
            Some(owner) => *owner == account,
            None => self.list.domains(account).contains(&domain),
        }
    }

    /// What the interface shows about the account of a tab.
    pub(super) fn describe(&self, tab: &OpenTab) -> Option<TabAccount> {
        if self.list.is_empty() {
            return None;
        }
        let shown = |id, paused| {
            let name = self.list.name(id)?;
            Some(TabAccount { id, name, paused })
        };
        if let Some(wish) = self.wish_for(tab.id()) {
            let is_paused = self.list.is_paused(wish.account);
            return shown(wish.account, wish.is_from_user || is_paused);
        }
        if let Some(id) = tab.account.filter(|id| self.list.is_other(*id)) {
            return shown(id, self.list.is_paused(id));
        }
        let website = self.list.website(&Domain::of(&tab.shown.url)?)?;
        shown(website.first.id, false)
    }

    pub(super) fn is_finishing(&self) -> bool {
        self.is_finishing
    }
}

impl<E: Engine> Profile<E> {
    /// Has to happen before the first window opens.
    pub(super) fn restore_accounts(&mut self, list: Option<AccountList>) {
        self.accounts.is_unreadable = list.is_none();
        self.accounts.list = list.unwrap_or_default();
        // The last account may be gone, but not its file if Meow ended too early.
        if self.can_have_accounts() && self.data.folder.account_data().exists("") {
            self.keep_only_known_accounts();
        }
    }

    /// Whether websites can have several accounts here.
    fn can_have_accounts(&self) -> bool {
        !self.is_temporary()
            && !self.accounts.is_unreadable
            && self.engine().can_separate_accounts()
    }

    fn vault(&mut self) -> &Vault {
        let (folder, secrets) = (
            self.data.folder.account_data(),
            self.shared.environment.secrets,
        );
        let wake = || self.shared.engine.waker(self.data.id);
        let vault = &mut self.accounts.vault;
        vault.get_or_insert_with(|| Vault::open(folder, secrets, wake()))
    }

    /// Nothing of an account that is gone may stay, and no new one may find it.
    fn keep_only_known_accounts(&mut self) {
        let known = self.accounts.list.stored().collect();
        self.vault().send(0, Request::Keep(known));
    }

    fn change_accounts<T>(&mut self, change: impl FnOnce(&mut AccountList) -> T) -> T {
        let result = change(&mut self.accounts.list);
        let file = self.data.folder.accounts();
        let writer = &mut self.accounts.writer;
        let writer = writer.get_or_insert_with(|| Writer::new(file, "accounts"));
        writer.save(self.accounts.list.clone());
        result
    }

    /// Shows what changed about accounts, in every tab and in open menus.
    fn show_accounts(&mut self) {
        let windows = self.windows.iter();
        let tabs: Vec<_> = windows.flat_map(|window| window.tabs.ids()).collect();
        for tab in tabs {
            self.update_tab(tab, |_| {});
        }
        self.describe_open_account_menus();
    }

    /// Has to follow every change of a tab.
    pub(super) fn show_account(&mut self, id: TabId) {
        if self.accounts.list.is_empty()
            && self.tab(id).is_none_or(|tab| tab.shown.account.is_none())
        {
            return;
        }
        let account = self.tab(id).and_then(|tab| self.accounts.describe(tab));
        let is_switching = self.accounts.wish_for(id).is_some();
        if let Some(tab) = self.tab_mut(id) {
            tab.shown.account = account;
            tab.shown.loading |= is_switching;
        }
    }

    pub(super) fn storage_of(&self, tab: TabId) -> Storage {
        if self.tab(tab).is_some_and(|tab| tab.account.is_some()) {
            Storage::Accounts
        } else {
            Storage::Profile
        }
    }

    /// Whether another account has the place of the one in this tab. Only the user can change that.
    pub(super) fn is_paused(&self, tab: TabId) -> bool {
        let account = self.tab(tab).and_then(|tab| tab.account);
        account.is_some_and(|account| self.accounts.list.is_paused(account))
    }

    /// Before the page of a tab loads. Returns whether its account is not there yet, which then loads first.
    pub(super) fn waits_for_account(&mut self, id: TabId) -> bool {
        if self.accounts.wish_for(id).is_some() {
            return true;
        }
        let Some(account) = self.tab(id).and_then(|tab| tab.account) else {
            return false;
        };
        if self.accounts.is_placed(account) {
            return false;
        }
        if !self.accounts.list.is_paused(account) {
            self.want(Goal::Use(Wish::automatic(id, account)));
        }
        true
    }
}
