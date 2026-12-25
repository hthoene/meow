//! Which websites belong to the account of a tab.
//!
//! A sign-in can lead over other websites, which then belong to the account as well. Everything else that the
//! user opens from there is what they always use, so it opens in the storage of the profile.

use meow_ui_protocol::{AccountId, TabId};

use super::Profile;
use crate::{Domain, engine::Engine, route::Route};

/// Whether an address says where to go afterwards. That is how websites lead to a sign-in.
fn returns_to(address: &str, domain: &Domain) -> bool {
    let rest = address.split_once('?').map(|(_, rest)| rest);
    rest.is_some_and(|rest| rest.contains(domain.as_str()))
}

impl<E: Engine> Profile<E> {
    /// The account for an address that opens from this tab. None stands for the storage of the profile.
    pub(in crate::profile) fn account_for(
        &self,
        source: Option<TabId>,
        address: &str,
    ) -> Option<AccountId> {
        let account = self.tab(source?)?.account?;
        self.accounts.covers(account, address).then_some(account)
    }

    /// See [`EventHandler::leaves_account`](crate::EventHandler::leaves_account).
    pub(crate) fn leaves_account(&self, tab: TabId, page: &str, address: &str) -> bool {
        let Some(account) = self.tab(tab).and_then(|tab| tab.account) else {
            return false;
        };
        let Some(website) = self.accounts.list.website_of(account) else {
            return false;
        };
        let is_website = Domain::of(address).is_some();
        is_website
            && Domain::of(page).as_ref() == Some(&website.domain)
            && !self.accounts.covers(account, address)
            && !returns_to(address, &website.domain)
    }

    /// A page has opened in a tab. If its website belongs to nobody yet, it belongs to the account of the tab.
    pub(in crate::profile) fn note_companion(&mut self, tab: TabId, address: &str) {
        let account = self.tab(tab).and_then(|tab| tab.account);
        let Some((account, domain)) = account.zip(Domain::of(address)) else {
            return;
        };
        let is_known = self.accounts.owners.contains_key(&domain);
        if !is_known && self.accounts.is_placed(account) {
            self.accounts.owners.insert(domain.clone(), account);
            self.change_accounts(|list| list.add_companion(account, domain));
        }
    }

    /// Shows an address that does not belong to the account of the tab. Returns false if it does.
    pub(in crate::profile) fn leave_account(&mut self, id: TabId, address: &str) -> bool {
        let Some(account) = self.tab(id).and_then(|tab| tab.account) else {
            return false;
        };
        if self.accounts.covers(account, address) {
            return false;
        }
        self.forget_wishes_of(id);
        if let Some(tab) = self.tab_mut(id) {
            tab.account = None;
            tab.route = Route::new(address);
        }
        self.update_tab(id, |tab| address.clone_into(&mut tab.url));
        self.follow_website(id);
        if self.is_in_engine(id) {
            self.accounts.returning.push(id);
            self.engine().unload_tab(id);
        } else {
            self.bring_back_page(id);
        }
        true
    }

    /// The page of the tab has gone. If it only had to leave the second storage, it loads again.
    pub(in crate::profile) fn page_unloaded(&mut self, id: TabId) {
        self.forget_page_of(id);
        let returning = &mut self.accounts.returning;
        if let Some(position) = returning.iter().position(|known| *known == id) {
            returning.remove(position);
            self.bring_back_page(id);
        }
        self.miss_page(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_for_signing_in_names_the_way_back() {
        let domain = Domain::of_host("site.example");
        for address in [
            "https://login.example/?next=https%3A%2F%2Fapp.site.example%2Fdone",
            "https://login.example/a?b=1&host=site.example",
        ] {
            assert!(returns_to(address, &domain), "{address}");
        }
        for address in [
            "https://news.example/site.example",
            "https://news.example/?a=b",
        ] {
            assert!(!returns_to(address, &domain), "{address}");
        }
    }
}
