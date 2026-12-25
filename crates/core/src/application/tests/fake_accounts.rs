//! The part of the engine that keeps accounts apart.

use super::fake_engine::FakeEngine;
use crate::{AccountStorage, Domain, Extent, ProfileId, TabId, WebsiteData, WindowId};

/// What the engine still has to do in the second storage.
pub(super) enum AccountCall {
    Unload(TabId),
    Read(Vec<Domain>),
    Replace(Vec<Domain>, Vec<WebsiteData>),
    Drop,
}

impl FakeEngine {
    fn call(&self, call: AccountCall) {
        self.0.borrow_mut().account_calls.push_back(call);
    }
}

/// The tests answer.
impl AccountStorage for FakeEngine {
    fn can_separate_accounts(&self) -> bool {
        true
    }
    fn unload_tab(&self, tab: TabId) {
        self.log(format!("unload {}", tab.0));
        self.call(AccountCall::Unload(tab));
    }
    fn read_accounts(&self, _profile: ProfileId, websites: Vec<Domain>, extent: Extent) {
        if extent == Extent::Unsaved {
            self.log("read what is not saved".to_owned());
        }
        self.call(AccountCall::Read(websites));
    }
    fn replace_accounts(&self, _profile: ProfileId, kept: Vec<Domain>, added: Vec<WebsiteData>) {
        self.call(AccountCall::Replace(kept, added));
    }
    fn drop_accounts(&self, _profile: ProfileId) {
        self.call(AccountCall::Drop);
    }
    fn show_nothing(&self, window: WindowId) {
        self.log(format!("show nothing in {}", window.0));
    }
}
