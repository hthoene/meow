//! How the second storage takes part in what happens in the engine.

use std::rc::Rc;

use cef::{Browser, CefString, Frame, ImplBrowser, ImplFrame};
use meow_core::{ProfileEvent, ProfileId, Storage, TabId};
use serde_json::json;
use tracing::error;

use super::{News, SecondStorage, places::Place, window};
use crate::{
    hidden_page::{Outcome, Purpose},
    interface,
    profile::Profile,
    state::{State, close_browser},
    tab::End,
};

impl State {
    /// Takes the window for the second storage out of sight, before Chrome shows it. Returns whether it is that one.
    pub(crate) fn adopt_window(&self, browser: &Browser) -> bool {
        let is_expected = |profile: &&Rc<Profile>| profile.accounts.is_expected.get();
        let profile = self.profiles.borrow().iter().find(is_expected).cloned();
        let Some(profile) = profile.filter(|_| self.profile_of_browser(browser).is_none()) else {
            return false;
        };
        profile.accounts.is_expected.set(false);
        let is_hidden = browser.host().is_some_and(|host| window::hide(&host));
        let storage = SecondStorage::new(profile.id, &profile.hooks, browser);
        let Some(storage) = storage.filter(|_| is_hidden) else {
            error!("the window for the second storage would be visible");
            close_browser(browser, true);
            return true;
        };
        profile.accounts.storage.replace(Some(storage));
        profile.accounts.with_context(|context| {
            interface::serve(context, self.interface_files, profile.own_pages());
        });
        for method in ["Page.enable", "Network.enable"] {
            profile.accounts.ask(method, &json!({}));
        }
        let bypass = json!({ "bypass": true });
        profile
            .accounts
            .ask("Network.setBypassServiceWorker", &bypass);
        true
    }

    /// Whether the user looks at a tab with another account.
    pub(crate) fn shows_account(&self) -> bool {
        let tab = self.focused_tab();
        tab.is_some_and(|tab| self.storage_of(tab) == Storage::Accounts)
    }

    /// Something else than Meow closed a window of Chrome, for example an extension.
    pub(crate) fn miss_window(&self, browser: &Browser) {
        let profiles = self.profiles.borrow();
        let is_own = |profile: &&Rc<Profile>| profile.accounts.is_window(browser);
        let profile = profiles.iter().find(is_own).cloned();
        drop(profiles);
        if let Some(profile) = profile {
            profile.accounts.end();
            self.emit_for_profile(profile.id, ProfileEvent::AccountsLost);
        }
    }

    /// A document has replaced another one in a tab.
    pub(crate) fn note_place(&self, tab: TabId, frame: &Frame) {
        let Some(profile) = self.profile_with_accounts(tab) else {
            return;
        };
        let mut around = Vec::new();
        let mut parent = frame.parent();
        while let Some(frame) = parent {
            around.push(CefString::from(&frame.url()).to_string());
            parent = frame.parent();
        }
        let address = CefString::from(&frame.url()).to_string();
        if let Some(place) = Place::new(&address, &around) {
            profile.accounts.note(place);
        }
    }

    /// None if the tab uses the storage of its profile.
    fn profile_with_accounts(&self, tab: TabId) -> Option<Rc<Profile>> {
        let tabs = self.tabs.borrow();
        let tab = tabs.iter().find(|known| known.id == tab)?;
        (tab.storage == Storage::Accounts).then(|| Rc::clone(&tab.owner.profile))
    }

    /// Lets extensions work in the second storage that were not there when it was created.
    pub(crate) fn allow_new_extensions(&self, profile: ProfileId) {
        let profile = self.profile(profile);
        if let Some(profile) = profile.filter(|profile| profile.accounts.is_open()) {
            self.call_from_page(&profile, &Purpose::AllowExtensions);
        }
    }

    pub(crate) fn report_allowed(&self, profile: &Rc<Profile>, outcome: &Outcome) {
        if matches!(outcome, Outcome::Failed) {
            error!("extensions do not work with other accounts");
        }
        self.finish_extensions(profile);
    }

    pub(crate) fn report_second_window(&self, profile: &Rc<Profile>, outcome: &Outcome) {
        profile.accounts.is_expected.set(false);
        if !matches!(outcome, Outcome::Done(_)) {
            error!("Chrome did not open the window for the second storage");
        }
        self.finish_window(profile);
    }

    pub(crate) fn receive_news(&self, profile: ProfileId, news: &News) {
        let Some(profile) = self.profile(profile) else {
            return;
        };
        match news {
            News::Answer { id, succeeded, .. } => error!(id, succeeded, "TRACE answer"),
            News::Opened(_) => error!("TRACE opened"),
            News::DatabaseChanged(_) => {}
        }
        match news {
            News::Answer {
                id,
                succeeded,
                answer,
            } => self.receive_answer_of_window(&profile, *id, *succeeded, answer),
            News::Opened(address) => self.finish_visit(&profile, address),
            News::DatabaseChanged(origin) => {
                let mut changed = profile.accounts.changed.borrow_mut();
                changed.insert(origin.clone());
            }
        }
    }

    pub(crate) fn unload_tab(&self, id: TabId) {
        self.end_quiet(id);
        self.dismiss_dialogs(id);
        self.with_tab(id, |tab| tab.end = Some(End::Unload));
        match self.tab_browser(id) {
            Some(browser) => close_browser(&browser, true),
            None => self.forget_tab(id),
        }
    }
}
