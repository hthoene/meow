//! Gives an account to a tab, see [`operation`](super::operation).

use std::collections::{BTreeMap, BTreeSet};

use meow_ui_protocol::{AccountId, QuestionTopic, TabId};
use tracing::error;

use super::{
    Profile,
    operation::{Goal, Operation, Stage, Wish},
};
use crate::{
    Domain, Extent, WebsiteData, WindowId, accounts::vault::Request, engine::Engine,
    profile::questions::Asker, website::website_name,
};

impl<E: Engine> Profile<E> {
    pub(super) fn begin_use(&mut self, wish: Wish) {
        let accounts = &self.accounts;
        let Some(tab) = self.tab(wish.tab) else {
            return self.forget_wish(&wish);
        };
        let is_obsolete =
            tab.account != Some(wish.account) || accounts.list.is_paused(wish.account);
        if accounts.list.website_of(wish.account).is_none() || !wish.is_from_user && is_obsolete {
            return;
        }
        let place = self.place_for(&wish);
        if place.is_none() || accounts.is_placed(wish.account) {
            if tab.account != place {
                self.start_operation(Goal::Use(wish), Stage::Loading);
                return self.ask_about_use();
            }
            if wish.activates {
                self.activate_now(wish.tab);
            }
            return self.bring_back_page(wish.tab);
        }
        let account = wish.account;
        self.start_operation(Goal::Use(wish), Stage::Loading);
        self.ask_vault(Stage::Loading, Request::Load(account));
        self.show_accounts();
    }

    /// What [`OpenTab::account`](crate::tabs::OpenTab::account) will be.
    fn place_for(&self, wish: &Wish) -> Option<AccountId> {
        Some(wish.account).filter(|account| self.accounts.list.is_other(*account))
    }

    fn current_wish(&self) -> Option<Wish> {
        self.accounts.current.as_ref()?.wish().cloned()
    }

    /// The account that has the place of this one at the moment.
    fn former(&self, account: AccountId) -> Option<AccountId> {
        let website = self.accounts.list.website_of(account)?;
        let former = *self.accounts.owners.get(&website.domain)?;
        let is_there = former != account && self.accounts.list.is_other(account);
        is_there.then_some(former)
    }

    /// The websites whose data has to go for this account.
    fn leaving(&self, account: AccountId) -> Vec<Domain> {
        let Some(former) = self.former(account) else {
            return Vec::new();
        };
        let list = &self.accounts.list;
        let own = list.website_of(account).map(|website| &website.domain);
        if list.website_of(former).map(|website| &website.domain) == own {
            let owners = self.accounts.owners.iter();
            let all = owners.filter(|(_, owner)| **owner == former);
            all.map(|(domain, _)| domain.clone()).collect()
        } else {
            // It only came along with an account of another website.
            own.cloned().into_iter().collect()
        }
    }

    /// The tabs whose page has to go.
    fn affected(&self, wish: &Wish) -> Vec<TabId> {
        let place = self.place_for(wish);
        let leaving = self.leaving(wish.account);
        self.tabs_with(|tab| {
            let changes = tab.id() == wish.tab && tab.account != place;
            let loses = tab.account.is_some_and(|account| {
                let mut own = leaving.iter();
                let shown = Domain::of(&tab.shown.url);
                own.any(|domain| Some(domain) == shown.as_ref())
                    || self.former(wish.account) == Some(account)
                        && self
                            .accounts
                            .list
                            .website_of(account)
                            .is_some_and(|website| leaving.contains(&website.domain))
            });
            tab.is_in_engine && (changes || loses)
        })
    }

    pub(super) fn ask_about_use(&mut self) {
        let Some(wish) = self.current_wish() else {
            return;
        };
        self.show_accounts();
        let mut tabs = self.affected(&wish);
        tabs.retain(|tab| wish.is_from_user && !self.is_asleep(*tab));
        self.enter_stage(Stage::Asking {
            tabs: tabs.clone(),
            is_used: false,
        });
        for tab in &tabs {
            self.engine().ask_if_unused(*tab);
        }
        if tabs.is_empty() {
            self.leave_pages();
        }
    }

    /// The engine found out whether the user started something in a tab.
    pub(in crate::profile) fn learn_use_for_accounts(&mut self, tab: TabId, used: bool) {
        let Some(Operation {
            stage: Stage::Asking { tabs, is_used },
            ..
        }) = &mut self.accounts.current
        else {
            return;
        };
        if !tabs.contains(&tab) {
            return;
        }
        *is_used |= used;
        tabs.retain(|known| *known != tab);
        if !tabs.is_empty() {
            return;
        }
        if *is_used {
            self.ask_user();
        } else {
            self.leave_pages();
        }
    }

    fn ask_user(&mut self) {
        let Some(wish) = self.current_wish() else {
            return;
        };
        let window = self
            .window_of(wish.tab)
            .and_then(|window| self.window(window));
        let asked = window.and_then(|window| window.tabs.active());
        let Some((asked, tab)) = asked.zip(self.tab(wish.tab)) else {
            return self.give_up();
        };
        let list = &self.accounts.list;
        let first = list
            .website_of(wish.account)
            .map(|website| website.first.id);
        let from = self.former(wish.account).or(tab.account).or(first);
        let names = from
            .and_then(|from| list.name(from))
            .zip(list.name(wish.account));
        let Some((from, to)) = names else {
            return self.give_up();
        };
        let website = website_name(&tab.shown.url);
        self.enter_stage(Stage::Question(asked));
        let topic = QuestionTopic::SwitchAccount { from, to };
        self.ask(asked, website, None, topic, Asker::Account);
    }

    pub(in crate::profile) fn decide_switch(&mut self, is_wanted: bool) {
        let stage = self.accounts.current.as_ref().map(|it| &it.stage);
        if !matches!(stage, Some(Stage::Question(_))) {
            return;
        }
        if is_wanted {
            self.leave_pages();
        } else {
            self.give_up();
        }
    }

    /// Another tab of this window becomes the visible one.
    pub(in crate::profile) fn leave_other_switch_question(&mut self, window: WindowId, tab: TabId) {
        let stage = self.accounts.current.as_ref().map(|it| &it.stage);
        if let Some(Stage::Question(asked)) = stage
            && *asked != tab
            && self.window_of(*asked) == Some(window)
        {
            self.give_up();
        }
    }

    /// The user goes on somewhere else instead of answering in this tab.
    pub(in crate::profile) fn leave_switch_question(&mut self, tab: TabId) {
        let stage = self.accounts.current.as_ref().map(|it| &it.stage);
        if matches!(stage, Some(Stage::Question(asked)) if *asked == tab) {
            self.give_up();
        }
    }

    /// Nothing has happened yet, and nothing will.
    pub(super) fn give_up(&mut self) {
        let Some(operation) = self.accounts.current.take() else {
            return;
        };
        if let Stage::Question(tab) = operation.stage {
            self.keep_questions(tab, |question| !matches!(question.asker, Asker::Account));
        }
        if let Goal::Use(wish) = &operation.goal {
            self.forget_wish(wish);
        }
        self.start_next();
    }

    pub(super) fn forget_wish(&mut self, wish: &Wish) {
        if wish.is_new {
            self.change_accounts(|list| list.remove(wish.account));
        }
        self.update_tab(wish.tab, |tab| tab.loading = false);
        self.show_accounts();
    }

    fn leave_pages(&mut self) {
        let Some(wish) = self.current_wish() else {
            return;
        };
        let affected = self.affected(&wish);
        if wish.activates {
            self.enter_stage(Stage::Unloading(Vec::new()));
            self.activate_now(wish.tab);
        }
        self.unload(&affected, Stage::Unloading);
    }

    /// No page uses any more what is about to change.
    pub(super) fn read_leaving(&mut self) {
        let Some(wish) = self.current_wish() else {
            return;
        };
        let leaving = self.leaving(wish.account);
        if leaving.is_empty() {
            return self.fill_place(&wish);
        }
        self.enter_stage(Stage::Reading);
        self.engine()
            .read_accounts(self.id(), leaving, Extent::Everything);
    }

    pub(in crate::profile) fn accounts_read(&mut self, data: Option<Vec<WebsiteData>>) {
        let current = self.accounts.current.as_ref();
        let Some(operation) = current.filter(|it| matches!(it.stage, Stage::Reading)) else {
            return;
        };
        let leaving = operation.wish().map(|wish| self.leaving(wish.account));
        let has_all = |data: &Vec<WebsiteData>| {
            let known: BTreeSet<_> = data.iter().map(|data| &data.domain).collect();
            leaving
                .iter()
                .flatten()
                .all(|domain| known.contains(domain))
        };
        let Some(data) = data.filter(has_all) else {
            error!("an account could not be read");
            return self.fail_operation();
        };
        if data.is_empty() {
            return self.finish_operation();
        }
        let is_everything = leaving.is_some();
        self.note_saving(&data, is_everything);
        let mut accounts = BTreeMap::<_, Vec<_>>::new();
        for data in data {
            if let Some(owner) = self.accounts.owners.get(&data.domain) {
                accounts.entry(*owner).or_default().push(data);
            }
        }
        let accounts = accounts.into_iter().collect();
        self.ask_vault(Stage::Storing, Request::Save(accounts));
    }

    pub(super) fn finish_storing(&mut self) {
        match self.current_wish() {
            Some(wish) => self.fill_place(&wish),
            None => self.finish_operation(),
        }
    }

    fn fill_place(&mut self, wish: &Wish) {
        let is_there = self.accounts.is_placed(wish.account);
        if is_there || self.place_for(wish).is_none() {
            return self.finish_use(wish);
        }
        let mut kept = self.accounts.owners.clone();
        for domain in self.leaving(wish.account) {
            kept.remove(&domain);
        }
        let operation = self.accounts.current.as_mut();
        let mut added = operation.map_or_default(|it| std::mem::take(&mut it.added));
        added.retain(|data| !kept.contains_key(&data.domain));
        self.enter_stage(Stage::Replacing);
        let kept = kept.into_keys().collect();
        self.engine().replace_accounts(self.id(), kept, added);
    }

    pub(in crate::profile) fn accounts_replaced(&mut self, succeeded: bool) {
        let stage = self.accounts.current.as_ref().map(|it| &it.stage);
        if !matches!(stage, Some(Stage::Replacing)) {
            return;
        }
        if !succeeded {
            return self.fail_operation();
        }
        let Some(wish) = self.current_wish() else {
            return self.finish_forgetting();
        };
        for domain in self.leaving(wish.account) {
            self.accounts.owners.remove(&domain);
        }
        for domain in self.accounts.list.domains(wish.account) {
            // Another account can have come to the same website for signing in.
            self.accounts.owners.entry(domain).or_insert(wish.account);
        }
        self.finish_use(&wish);
    }

    fn finish_use(&mut self, wish: &Wish) {
        let (place, now) = (self.place_for(wish), self.now());
        self.change_accounts(|list| list.place(wish.account, now));
        if let Some(tab) = self.tab_mut(wish.tab) {
            tab.account = place;
        }
        self.remember_tabs();
        if let Some(operation) = &mut self.accounts.current {
            operation.unloaded.retain(|tab| *tab != wish.tab);
            operation.unloaded.insert(0, wish.tab);
        }
        self.finish_operation();
    }
}
