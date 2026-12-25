//! Several accounts on one website, of which each tab uses one.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::TabId;

/// Identifies an account within its profile. The number never changes and is never used again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AccountId(pub u32);

/// What the user calls an account. The interface suggests a name and never sends an empty one, which would
/// change nothing. `Debug` hides it to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(from = "String")]
#[cfg_attr(test, ts(as = "String"))]
pub struct AccountName(String);

impl AccountName {
    /// Longer names are cut off. The interface knows the same limit.
    const MAX_LENGTH: usize = 40;

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for AccountName {
    fn from(name: String) -> Self {
        let name: String = name.trim().chars().take(Self::MAX_LENGTH).collect();
        Self(name.trim_end().to_owned())
    }
}

impl fmt::Debug for AccountName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccountName(..)")
    }
}

/// One of the accounts of a website.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Account {
    pub id: AccountId,
    pub name: AccountName,
}

/// The account that a tab uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TabAccount {
    pub id: AccountId,
    pub name: AccountName,
    /// Another account has its place, so the page is gone. Showing the tab brings the account back. Until
    /// that is done, the tab is [loading](crate::Tab::loading) as well.
    pub paused: bool,
}

/// The accounts of the visible website.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AccountMenu {
    /// The visible tab.
    pub tab: TabId,
    /// The registered domain, which all accounts share.
    pub site: String,
    /// The one that every website starts with comes first. It always stays open. Empty as long as the
    /// website has no other one.
    pub accounts: Vec<Account>,
    /// The one of the tab, or none as long as there are no accounts.
    pub current: Option<AccountId>,
    /// The one that is open beside the first. All others take its place, and none of them can show
    /// notifications.
    pub second: Option<AccountId>,
    /// The one that is about to take that place.
    pub switching: Option<AccountId>,
    /// Those whose sign-in cannot be kept completely while another one has their place.
    pub incomplete: Vec<AccountId>,
}

impl fmt::Debug for AccountMenu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountMenu")
            .field("tab", &self.tab)
            .finish_non_exhaustive()
    }
}

/// What the user does with the accounts of a website.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum AccountCommand {
    /// Asks for the accounts of the visible website. The answer is
    /// [`UiEvent::Accounts`](crate::UiEvent::Accounts).
    Describe,
    /// Changes the account of a tab and closes the menu.
    Use { tab: TabId, account: AccountId },
    /// Creates an account and uses it in the tab, where the user signs in then. Closes the menu.
    Add {
        tab: TabId,
        name: AccountName,
        /// The name of the one that the website had so far, if this is the second one.
        first: Option<AccountName>,
    },
    Rename {
        account: AccountId,
        name: AccountName,
    },
    /// Forgets the sign-in of an account. Its tabs use the first one, which cannot be removed.
    Remove { account: AccountId },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_trimmed_and_limited() {
        let name = |text: &str| AccountName::from(text.to_owned()).as_str().to_owned();
        assert_eq!(name("  Work \n"), "Work");
        assert_eq!(name(&"ä".repeat(50)), "ä".repeat(40));
    }

    #[test]
    fn logs_never_name_accounts() {
        let account = Account {
            id: AccountId(2),
            name: AccountName::from("Work".to_owned()),
        };
        assert!(!format!("{account:?}").contains("Work"));
    }
}
