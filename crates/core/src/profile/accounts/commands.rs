//! What the user does with the accounts of a website.

use meow_ui_protocol::{AccountCommand, AccountId, AccountMenu, AccountName, TabId, UiEvent};

use super::{
    Profile,
    operation::{Goal, Wish},
};
use crate::{
    Domain, WindowId,
    engine::Engine,
    window::{MenuTopic, Window},
};

impl<E: Engine> Profile<E> {
    pub(in crate::profile) fn account_command(
        &mut self,
        window: WindowId,
        command: AccountCommand,
    ) {
        match command {
            AccountCommand::Describe => self.describe_accounts(window),
            AccountCommand::Use { tab, account } => {
                self.close_menu(window);
                self.use_account(tab, account, false);
            }
            AccountCommand::Add { tab, name, first } => {
                self.close_menu(window);
                self.add_account(window, tab, name, first);
            }
            AccountCommand::Rename { account, name } => {
                self.change_accounts(|list| list.rename(account, name));
                self.show_accounts();
            }
            AccountCommand::Remove { account } => {
                self.remove_account(account);
                let website = self.website_for_accounts(window);
                let list = &self.accounts.list;
                if website.is_some_and(|(_, domain)| list.website(&domain).is_none()) {
                    self.close_menu(window);
                }
            }
        }
    }

    fn use_account(&mut self, tab: TabId, account: AccountId, is_new: bool) {
        self.want(Goal::Use(Wish {
            tab,
            account,
            activates: false,
            is_new,
            is_from_user: true,
        }));
    }

    /// Shows a tab whose account has to come back first. Until that is certain, the visible one stays.
    pub(in crate::profile) fn activate_paused(&mut self, tab: TabId) {
        if let Some(account) = self.tab(tab).and_then(|tab| tab.account) {
            self.want(Goal::Use(Wish {
                tab,
                account,
                activates: true,
                is_new: false,
                is_from_user: true,
            }));
        }
    }

    fn add_account(
        &mut self,
        window: WindowId,
        tab: TabId,
        name: AccountName,
        first: Option<AccountName>,
    ) {
        let website = self.website_for_accounts(window);
        let Some((_, domain)) = website.filter(|(visible, _)| *visible == tab) else {
            return;
        };
        let now = self.now();
        let account = self.change_accounts(|list| list.add(&domain, name, first, now));
        if let Some(account) = account {
            self.keep_only_known_accounts();
            self.use_account(tab, account, true);
        }
    }

    /// The visible tab and the website whose accounts it can have.
    fn website_for_accounts(&self, window: WindowId) -> Option<(TabId, Domain)> {
        if !self.can_have_accounts() || self.is_app_window(window) {
            return None;
        }
        let tabs = &self.window(window)?.tabs;
        let tab = tabs.get(tabs.active()?)?;
        // The page of a sign-in can belong to another website.
        let account = tab.account.and_then(|id| self.accounts.list.website_of(id));
        let domain = match account {
            Some(website) => website.domain.clone(),
            None => Domain::of(&tab.shown.url)?,
        };
        Some((tab.id(), domain))
    }

    fn describe_accounts(&mut self, window: WindowId) {
        let menu = self.website_for_accounts(window).map(|(tab, domain)| {
            let site = domain.as_str().to_owned();
            let Some(website) = self.accounts.list.website(&domain) else {
                return AccountMenu {
                    tab,
                    site,
                    accounts: Vec::new(),
                    current: None,
                    second: None,
                    switching: None,
                    incomplete: Vec::new(),
                };
            };
            let accounts = website.all();
            let is_own = |id: &AccountId| accounts.iter().any(|account| account.id == *id);
            let wish = self.accounts.current.as_ref().and_then(|it| it.wish());
            let wish = wish.map(|wish| wish.account).filter(is_own);
            let shown = self.tab(tab).and_then(|tab| self.accounts.describe(tab));
            AccountMenu {
                tab,
                site,
                current: shown.map(|account| account.id),
                second: website.second,
                switching: wish.filter(|id| self.accounts.list.is_other(*id)),
                incomplete: website.incomplete(),
                accounts,
            }
        });
        let is_open = |window: &Window| matches!(window.menu, Some(MenuTopic::Accounts));
        if menu.is_none() && self.window(window).is_some_and(is_open) {
            self.close_menu(window);
        }
        let menu = menu.map(Box::new);
        self.emit(window, &UiEvent::Accounts { menu });
    }

    /// Also for windows whose tab is paused, because they show in the place of its page what is open instead.
    pub(super) fn describe_open_account_menus(&mut self) {
        let windows: Vec<_> = self.windows.iter().map(|window| window.id).collect();
        for id in windows {
            let Some(window) = self.window(id) else {
                continue;
            };
            let is_open = matches!(window.menu, Some(MenuTopic::Accounts));
            let is_paused = window.tabs.active().is_some_and(|tab| self.is_paused(tab));
            if is_open || is_paused {
                self.describe_accounts(id);
            }
        }
    }

    /// The user closed the tab or uses it for something else.
    pub(super) fn forget_wishes_of(&mut self, tab: TabId) {
        self.accounts.returning.retain(|known| *known != tab);
        let is_about = |wish: &Wish| wish.tab == tab;
        let waiting = &mut self.accounts.waiting;
        waiting.retain(|goal| !matches!(goal, Goal::Use(wish) if is_about(wish)));
        let current = self.accounts.current.as_ref();
        if current.is_some_and(|it| it.can_stop() && it.wish().is_some_and(is_about)) {
            self.give_up();
        }
    }

    /// The tab is gone. `had_page` says whether the second storage had to do with it until now.
    pub(in crate::profile) fn forget_account_of(&mut self, tab: TabId, had_page: bool) {
        self.leave_switch_question(tab);
        self.forget_wishes_of(tab);
        self.learn_use_for_accounts(tab, false);
        self.miss_page(tab);
        if had_page {
            self.want(Goal::Save);
        }
    }
}
