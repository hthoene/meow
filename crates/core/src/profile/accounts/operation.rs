//! Changes what is in the second storage, one thing after the other.
//!
//! To give an account the place of another one, Meow
//!
//! 1. loads what the new one stored earlier,
//! 2. finds out whether the user started something in a tab that would load again, and asks them then,
//! 3. closes the pages of all tabs that use what is about to change,
//! 4. reads what the old one stored and saves it,
//! 5. replaces it in the engine, which makes sure that nothing is left, and
//! 6. loads the pages again.
//!
//! Whatever fails before the fifth step leaves the old account in its place. After that nobody knows what the
//! second storage contains. It then goes as a whole, and everything returns as it was saved.

use std::time::Duration;

use meow_ui_protocol::{AccountId, TabId, UiEvent};
use tracing::error;

use super::Profile;
use crate::{
    WebsiteData,
    accounts::{
        WebsiteAccounts,
        vault::{Answer, Request, Vault},
    },
    engine::{Engine, Reminder},
};

/// Large websites take some seconds. After this time, something hangs.
const PATIENCE: Duration = Duration::from_secs(30);

/// An account for a tab.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Wish {
    pub(super) tab: TabId,
    /// Also the first one of the website.
    pub(super) account: AccountId,
    /// Whether the tab only becomes the visible one with it.
    pub(super) activates: bool,
    /// Whether the account goes again if the user decides against it.
    pub(super) is_new: bool,
    /// Otherwise the tab only needs its own account back.
    pub(super) is_from_user: bool,
}

impl Wish {
    pub(super) fn automatic(tab: TabId, account: AccountId) -> Self {
        Self {
            tab,
            account,
            activates: false,
            is_new: false,
            is_from_user: false,
        }
    }
}

pub(super) enum Goal {
    Use(Wish),
    /// Saves what changed.
    Save,
    /// Removes what is stored about these accounts. Those that the list does not contain any more are gone for
    /// good.
    Forget {
        accounts: Vec<AccountId>,
        /// Whether the user cleared their browsing data.
        is_clearing: bool,
    },
    /// Builds the second storage again from what is saved.
    Rebuild,
}

pub(super) enum Stage {
    /// What the new account stored.
    Loading,
    /// The engine finds out whether the tabs are in use.
    Asking {
        tabs: Vec<TabId>,
        is_used: bool,
    },
    /// The user decides, in this tab.
    Question(TabId),
    Unloading(Vec<TabId>),
    Reading,
    Storing,
    /// The files of accounts disappear.
    Forgetting,
    Replacing,
    /// Like `Unloading`, before the second storage goes.
    Leaving(Vec<TabId>),
}

pub(super) struct Operation {
    pub(super) goal: Goal,
    pub(super) stage: Stage,
    /// Tabs that had a page before.
    pub(super) unloaded: Vec<TabId>,
    /// What the new account stored.
    pub(super) added: Vec<WebsiteData>,
    /// False once something could not be removed.
    pub(super) is_complete: bool,
}

impl Operation {
    pub(super) fn new(goal: Goal) -> Self {
        Self {
            goal,
            stage: Stage::Loading,
            unloaded: Vec::new(),
            added: Vec::new(),
            is_complete: true,
        }
    }

    pub(super) fn wish(&self) -> Option<&Wish> {
        match &self.goal {
            Goal::Use(wish) => Some(wish),
            _ => None,
        }
    }

    /// Whether nothing has happened yet.
    pub(super) fn can_stop(&self) -> bool {
        matches!(
            self.stage,
            Stage::Loading | Stage::Asking { .. } | Stage::Question(_)
        )
    }
}

impl<E: Engine> Profile<E> {
    /// Does this as soon as possible. Of several wishes of the user, only the last one counts.
    pub(super) fn want(&mut self, goal: Goal) {
        if self.is_deleted {
            return;
        }
        let is_known = |known: &Goal| match (&goal, known) {
            (Goal::Use(new), Goal::Use(old)) => new == old,
            (Goal::Save, Goal::Save) => true,
            _ => false,
        };
        let current = self.accounts.current.as_ref().map(|it| &it.goal);
        let is_running = matches!(goal, Goal::Use(_)) && current.is_some_and(is_known);
        if is_running || self.accounts.waiting.iter().any(is_known) {
            return;
        }
        if matches!(&goal, Goal::Use(wish) if wish.is_from_user) {
            self.forget_old_wishes();
        }
        self.accounts.waiting.push_back(goal);
        self.start_next();
    }

    fn forget_old_wishes(&mut self) {
        let mut old = Vec::new();
        self.accounts.waiting.retain(|goal| match goal {
            Goal::Use(wish) if wish.is_from_user => {
                old.push(wish.clone());
                false
            }
            _ => true,
        });
        for wish in old {
            self.forget_wish(&wish);
        }
        let current = self.accounts.current.as_ref();
        if current.is_some_and(|it| it.can_stop() && it.wish().is_some_and(|it| it.is_from_user)) {
            self.give_up();
        }
    }

    pub(super) fn start_next(&mut self) {
        while self.accounts.current.is_none() {
            let Some(goal) = self.accounts.waiting.pop_front() else {
                self.accounts.is_finishing = false;
                return;
            };
            match goal {
                Goal::Use(wish) => self.begin_use(wish),
                Goal::Save => self.begin_saving(),
                Goal::Forget { .. } => self.begin_forgetting(goal),
                Goal::Rebuild => self.leave_storage(goal, Vec::new()),
            }
        }
    }

    pub(super) fn start_operation(&mut self, goal: Goal, stage: Stage) {
        self.accounts.current = Some(Operation::new(goal));
        self.enter_stage(stage);
    }

    /// Goes on with this, and notices if it takes too long. Returns the number of the step.
    pub(super) fn enter_stage(&mut self, stage: Stage) -> u32 {
        error!(stage = ?std::mem::discriminant(&stage), "TRACE stage");
        let has_limit = !matches!(stage, Stage::Question(_));
        if let Some(operation) = &mut self.accounts.current {
            operation.stage = stage;
        }
        let step = self.accounts.last_step.wrapping_add(1).max(1);
        self.accounts.last_step = step;
        if has_limit {
            let reminder = Reminder::AccountStep(step);
            self.engine().remind(self.id(), reminder, PATIENCE);
        }
        step
    }

    pub(super) fn ask_vault(&mut self, stage: Stage, request: Request) {
        let step = self.enter_stage(stage);
        self.vault().send(step, request);
    }

    pub(in crate::profile) fn expire_account_step(&mut self, step: u32) {
        if self.accounts.current.is_some() && self.accounts.last_step == step {
            error!("changing accounts takes too long");
            self.fail_operation();
        }
    }

    /// The vault did what it was asked for.
    pub(in crate::profile) fn receive_accounts(&mut self) {
        let answers = self.accounts.vault.as_ref().map(Vault::answers);
        for (step, answer) in answers.into_iter().flatten() {
            self.use_account_answer(step, answer);
        }
    }

    fn use_account_answer(&mut self, step: u32, answer: Answer) {
        error!(step, last = self.accounts.last_step, "TRACE vault");
        let current = self.accounts.current.as_mut();
        let Some(operation) = current.filter(|_| step == self.accounts.last_step) else {
            return;
        };
        match (&operation.stage, answer) {
            (Stage::Loading, Answer::Loaded(Some(data))) => {
                operation.added = data;
                self.ask_about_use();
            }
            (Stage::Storing, Answer::Saved(true)) => self.finish_storing(),
            (Stage::Forgetting, Answer::Kept(is_done)) => {
                operation.is_complete &= is_done;
                self.unload_forgotten();
            }
            _ => self.fail_operation(),
        }
    }

    /// Returns false if nothing is left to wait for.
    #[cfg(test)]
    pub(crate) fn wait_for_accounts(&mut self) -> bool {
        let stage = self.accounts.current.as_ref().map(|it| &it.stage);
        let waits = matches!(
            stage,
            Some(Stage::Loading | Stage::Storing | Stage::Forgetting)
        );
        let answer = self
            .accounts
            .vault
            .as_ref()
            .filter(|_| waits)
            .map(Vault::wait);
        if let Some((step, answer)) = answer {
            self.use_account_answer(step, answer);
        }
        waits
    }

    /// The operation is over, whatever became of it. Everything loads again that has a place now.
    pub(super) fn finish_operation(&mut self) {
        let Some(operation) = self.accounts.current.take() else {
            return;
        };
        self.release_removed_accounts();
        if let Goal::Use(wish) = &operation.goal {
            self.update_tab(wish.tab, |tab| tab.loading = false);
        }
        self.show_accounts();
        let mut tabs = operation.unloaded;
        if matches!(operation.goal, Goal::Rebuild) {
            // The engine could not open them.
            tabs.extend(self.windows.iter().filter_map(|it| it.tabs.active()));
        }
        for tab in tabs {
            self.bring_back_page(tab);
        }
        if let Goal::Forget {
            is_clearing: true, ..
        } = operation.goal
        {
            self.finish_clearing_accounts(operation.is_complete);
        }
        self.expect_saving();
        self.start_next();
    }

    pub(super) fn fail_operation(&mut self) {
        let Some(operation) = self.accounts.current.take() else {
            return;
        };
        self.accounts.saving.has_failed = true;
        let wish = operation.wish().cloned();
        match (&operation.stage, &operation.goal) {
            // The tabs that did not go still work.
            (Stage::Leaving(_), _) => {
                self.accounts.current = Some(operation);
                self.finish_leaving();
            }
            (Stage::Replacing, _) | (_, Goal::Forget { .. }) => {
                let operation = Operation {
                    is_complete: false,
                    ..operation
                };
                self.leave_storage(operation.goal, operation.unloaded);
            }
            _ => {
                self.accounts.current = Some(operation);
                self.finish_operation();
            }
        }
        if let Some(wish) = wish {
            self.report_failed_switch(&wish);
        }
    }

    fn report_failed_switch(&mut self, wish: &Wish) {
        let account = self.accounts.list.website_of(wish.account);
        let accounts = account.map(WebsiteAccounts::all).into_iter().flatten();
        let account = accounts
            .into_iter()
            .find(|account| account.id == wish.account);
        if let (Some(window), Some(account)) = (self.window_of(wish.tab), account) {
            let tab = wish.tab;
            self.emit(window, &UiEvent::AccountSwitchFailed { tab, account });
        }
    }

    /// The second storage is gone without anybody asking for that.
    pub(in crate::profile) fn lose_accounts(&mut self) {
        error!("the storage for other accounts is gone");
        self.accounts.owners.clear();
        match self.accounts.current.take() {
            Some(operation) if matches!(operation.stage, Stage::Leaving(_)) => {
                self.accounts.current = Some(operation);
            }
            Some(operation) if operation.can_stop() => {
                self.accounts.current = Some(operation);
                self.accounts.waiting.push_front(Goal::Rebuild);
                self.give_up();
            }
            Some(operation) => {
                let wish = operation.wish().cloned();
                self.leave_storage(operation.goal, operation.unloaded);
                if let Some(wish) = wish {
                    self.report_failed_switch(&wish);
                }
            }
            None => self.want(Goal::Rebuild),
        }
    }
}
