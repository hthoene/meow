//! The accounts that a profile has on websites.
//!
//! The first account of a website is where everything else of the profile is. All others share a second storage,
//! see [`AccountStorage`](crate::AccountStorage). Every website has a place for one account there, and the
//! [`vault`] keeps what the others stored.

pub(crate) mod vault;

use std::{
    collections::BTreeSet,
    io::{self, ErrorKind},
    mem::{replace, take},
};

use meow_files::Files;
use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{Account, AccountId, AccountName};
use serde::{Deserialize, Serialize};
use tracing::error;

use crate::{Domain, stored_file::StoredFile};

/// The websites with more than one account.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct AccountList {
    websites: Vec<WebsiteAccounts>,
    /// No number is ever used twice, so that nothing old can appear in a new account.
    last_id: u32,
    /// Accounts that only have a file, because the list that knew them is damaged. Someone could still repair it.
    lost: BTreeSet<AccountId>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WebsiteAccounts {
    pub(crate) domain: Domain,
    pub(crate) first: Account,
    others: Vec<OtherAccount>,
    /// The one that has the place in the second storage.
    pub(crate) second: Option<AccountId>,
}

/// An account that is not the first one of its website.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OtherAccount {
    #[serde(flatten)]
    account: Account,
    /// Other websites that the user reached from there, such as one for signing in.
    #[serde(default)]
    companions: BTreeSet<Domain>,
    #[serde(default)]
    used_at: u64,
    /// Whether the website stored something that cannot be kept.
    #[serde(default)]
    is_incomplete: bool,
}

impl WebsiteAccounts {
    /// All of them, the first one first.
    pub(crate) fn all(&self) -> Vec<Account> {
        let others = self.others.iter().map(|other| other.account.clone());
        [self.first.clone()].into_iter().chain(others).collect()
    }

    pub(crate) fn incomplete(&self) -> Vec<AccountId> {
        let incomplete = self.others.iter().filter(|other| other.is_incomplete);
        incomplete.map(|other| other.account.id).collect()
    }

    fn has(&self, id: AccountId) -> bool {
        self.first.id == id || self.others.iter().any(|other| other.account.id == id)
    }
}

impl AccountList {
    /// Reads the list, which need not exist. `stored` is the folder of the [`vault`]. None means that both must
    /// stay as they are, because they may be fine although nobody can read them now.
    pub(crate) fn open(file: &StoredFile, stored: &Files) -> Option<Self> {
        let read = file.read().or_else(|cause| {
            error!(kind = ?cause.kind(), "cannot read the accounts");
            match cause.kind() {
                ErrorKind::InvalidData | ErrorKind::UnexpectedEof => {
                    file.set_aside().map(|()| None)
                }
                _ => Err(cause),
            }
        });
        let list = read.and_then(|list| list.map_or_else(|| Self::without_names(stored), Ok));
        let list = list.inspect_err(|cause| {
            error!(kind = ?cause.kind(), "websites have only one account for now");
        });
        list.ok()
    }

    fn without_names(stored: &Files) -> io::Result<Self> {
        let lost = vault::stored_accounts(stored)?;
        Ok(Self {
            last_id: lost.last().map_or(0, |last| last.0),
            lost,
            ..Self::default()
        })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.websites.is_empty()
    }

    pub(crate) fn website(&self, domain: &Domain) -> Option<&WebsiteAccounts> {
        let mut websites = self.websites.iter();
        websites.find(|website| website.domain == *domain)
    }

    /// The website that an account belongs to.
    pub(crate) fn website_of(&self, id: AccountId) -> Option<&WebsiteAccounts> {
        self.websites.iter().find(|website| website.has(id))
    }

    pub(crate) fn name(&self, id: AccountId) -> Option<AccountName> {
        let accounts = self.website_of(id)?.all();
        let mut accounts = accounts.into_iter();
        Some(accounts.find(|account| account.id == id)?.name)
    }

    /// Everything that is not the first account of a website.
    pub(crate) fn others(&self) -> impl Iterator<Item = AccountId> {
        let others = self.websites.iter().flat_map(|website| &website.others);
        others.map(|other| other.account.id)
    }

    /// The accounts whose files have to stay.
    pub(crate) fn stored(&self) -> impl Iterator<Item = AccountId> {
        self.others().chain(self.lost.iter().copied())
    }

    pub(crate) fn has_lost(&self) -> bool {
        !self.lost.is_empty()
    }

    /// Returns the accounts that nobody can use any more, and does not keep them from now on.
    pub(crate) fn give_up_lost(&mut self) -> BTreeSet<AccountId> {
        take(&mut self.lost)
    }

    /// Whether the account belongs into the second storage.
    pub(crate) fn is_other(&self, id: AccountId) -> bool {
        self.other(id).is_some()
    }

    fn other(&self, id: AccountId) -> Option<&OtherAccount> {
        let mut others = self.websites.iter().flat_map(|website| &website.others);
        others.find(|other| other.account.id == id)
    }

    fn other_mut(&mut self, id: AccountId) -> Option<&mut OtherAccount> {
        let websites = self.websites.iter_mut();
        let mut others = websites.flat_map(|website| &mut website.others);
        others.find(|other| other.account.id == id)
    }

    fn next_id(&mut self, now: Timestamp) -> AccountId {
        // Unique even if the list is lost.
        let seconds = u32::try_from(now.0 / 1000).unwrap_or_default();
        self.last_id = (self.last_id + 1).max(seconds);
        AccountId(self.last_id)
    }

    /// Adds an account. The one that the website had so far gets a name with the second one. None if a name is
    /// missing.
    pub(crate) fn add(
        &mut self,
        domain: &Domain,
        name: AccountName,
        first: Option<AccountName>,
        now: Timestamp,
    ) -> Option<AccountId> {
        let is_missing = |name: &AccountName| name.as_str().is_empty();
        if is_missing(&name) {
            return None;
        }
        if self.website(domain).is_none() {
            let account = Account {
                name: first.filter(|name| !is_missing(name))?,
                id: self.next_id(now),
            };
            self.websites.push(WebsiteAccounts {
                domain: domain.clone(),
                first: account,
                others: Vec::new(),
                second: None,
            });
        }
        let id = self.next_id(now);
        let mut websites = self.websites.iter_mut();
        let website = websites.find(|website| website.domain == *domain)?;
        website.others.push(OtherAccount {
            account: Account { id, name },
            companions: BTreeSet::new(),
            used_at: 0,
            is_incomplete: false,
        });
        Some(id)
    }

    pub(crate) fn rename(&mut self, id: AccountId, name: AccountName) {
        if name.as_str().is_empty() {
            return;
        }
        let first = self.websites.iter_mut().map(|website| &mut website.first);
        if let Some(account) = first.into_iter().find(|account| account.id == id) {
            account.name = name;
        } else if let Some(other) = self.other_mut(id) {
            other.account.name = name;
        }
    }

    /// Does nothing to the first account of a website. That is the only one again after the last other one.
    pub(crate) fn remove(&mut self, id: AccountId) {
        for website in &mut self.websites {
            website.others.retain(|other| other.account.id != id);
            website.second.take_if(|second| *second == id);
        }
        self.websites.retain(|website| !website.others.is_empty());
    }

    /// The account has the second place from now on.
    pub(crate) fn place(&mut self, id: AccountId, now: Timestamp) {
        if !self.is_other(id) {
            return;
        }
        let mut websites = self.websites.iter_mut();
        if let Some(website) = websites.find(|website| website.has(id)) {
            website.second = Some(id);
        }
        self.use_at(id, now);
    }

    /// Whether another account has the place of this one.
    pub(crate) fn is_paused(&self, id: AccountId) -> bool {
        self.is_other(id)
            && self
                .website_of(id)
                .is_some_and(|website| website.second != Some(id))
    }

    /// The website of an account and all others that come with it.
    pub(crate) fn domains(&self, id: AccountId) -> Vec<Domain> {
        let own = self.website_of(id).map(|website| website.domain.clone());
        let companions = self.other(id).into_iter().flat_map(|it| &it.companions);
        own.into_iter().chain(companions.cloned()).collect()
    }

    pub(crate) fn add_companion(&mut self, id: AccountId, domain: Domain) {
        if let Some(other) = self.other_mut(id) {
            other.companions.insert(domain);
        }
    }

    pub(crate) fn use_at(&mut self, id: AccountId, now: Timestamp) {
        if let Some(other) = self.other_mut(id) {
            other.used_at = now.0;
        }
    }

    pub(crate) fn used_since(&self, since: Timestamp) -> Vec<AccountId> {
        let others = self.websites.iter().flat_map(|website| &website.others);
        let used = others.filter(|other| other.used_at >= since.0);
        used.map(|other| other.account.id).collect()
    }

    /// Returns whether that is new.
    pub(crate) fn set_incomplete(&mut self, id: AccountId, is_incomplete: bool) -> bool {
        let other = self.other_mut(id);
        other.is_some_and(|other| replace(&mut other.is_incomplete, is_incomplete) != is_incomplete)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Timestamp = Timestamp(5);

    fn name(name: &str) -> AccountName {
        AccountName::from(name.to_owned())
    }

    #[test]
    fn a_website_has_accounts_as_long_as_there_is_a_second_one() {
        let domain = Domain::of_host("a.example");
        let mut list = AccountList::default();
        assert_eq!(list.add(&domain, name("Work"), None, NOW), None);
        assert_eq!(list.add(&domain, name(" "), Some(name("Home")), NOW), None);
        let work = list
            .add(&domain, name("Work"), Some(name("Home")), NOW)
            .unwrap();
        let club = list.add(&domain, name("Club"), None, NOW).unwrap();
        let website = list.website(&domain).unwrap();
        let names: Vec<_> = website.all().iter().map(|it| it.name.clone()).collect();
        assert_eq!(names, [name("Home"), name("Work"), name("Club")]);

        let first = website.first.id;
        list.remove(first);
        assert!(!list.is_empty() && !list.is_other(first));
        list.place(work, NOW);
        assert!(list.is_paused(club) && !list.is_paused(work) && !list.is_paused(first));
        list.remove(work);
        assert_eq!(list.website(&domain).unwrap().second, None);
        list.remove(club);
        assert!(list.is_empty());
        let next = list.add(&domain, name("Work"), Some(name("Home")), NOW);
        assert!(next.is_some_and(|next| next > club));
    }

    #[test]
    fn the_file_keeps_everything() {
        let domain = Domain::of_host("a.example");
        let mut list = AccountList::default();
        let work = list
            .add(&domain, name("Work"), Some(name("Home")), NOW)
            .unwrap();
        list.place(work, NOW);
        list.add_companion(work, Domain::of_host("login.example"));
        assert!(list.set_incomplete(work, true));
        let text = serde_json::to_string(&list).unwrap();
        let read: AccountList = serde_json::from_str(&text).unwrap();
        assert_eq!(read.domains(work).len(), 2);
        assert_eq!(read.used_since(NOW), [work]);
        assert_eq!(read.website(&domain).unwrap().incomplete(), [work]);
        assert!(!read.is_paused(work));
    }
}
