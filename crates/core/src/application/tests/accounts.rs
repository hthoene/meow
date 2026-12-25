//! Several accounts on one website. The second storage is a list here that says who is signed in where.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::{
    fake_accounts::AccountCall,
    fixture::{Fixture, wait},
};
use crate::{
    Domain, EventHandler, PagePlace, ProfileEvent, ProfileId, Reminder, TabEvent, TabId,
    WebsiteData, WindowEvent,
};

const SITE: &str = "https://a.example/";
/// The first account of [`SITE`], and those that follow.
const HOME: u32 = 1;
const WORK: u32 = 2;
const CLUB: u32 = 3;

/// Windows with accounts and what the engine keeps for them.
struct Accounts {
    fixture: Fixture,
    storage: BTreeMap<Domain, String>,
    /// The tabs in which the user started something.
    used: Vec<u32>,
    /// The engine cannot read or replace anything.
    is_broken: bool,
}

impl Accounts {
    fn new(fixture: Fixture) -> Self {
        Self {
            fixture,
            storage: BTreeMap::new(),
            used: Vec::new(),
            is_broken: false,
        }
    }

    /// The tab 2 shows the website and uses its second account.
    fn with_work() -> Self {
        let mut fixture = Fixture::new();
        fixture.open(1, SITE);
        let mut accounts = Self::new(fixture);
        accounts.add(2, "Work", Some("Home"));
        accounts.sign_in("work");
        accounts
    }

    /// Does what the engine and the thread for files do, until nothing is left. Returns the calls.
    fn settle(&mut self) -> Vec<String> {
        let mut calls = Vec::new();
        loop {
            let new = self.fixture.calls();
            for call in &new {
                if let Some(tab) = call.strip_prefix("ask ").and_then(|tab| tab.parse().ok()) {
                    let is_used = self.used.contains(&tab);
                    self.fixture.tab(tab, TabEvent::UseKnown { is_used });
                }
            }
            let next = self.fixture.engine.0.borrow_mut().account_calls.pop_front();
            let is_done = new.is_empty() && next.is_none();
            calls.extend(new);
            if let Some(call) = next {
                self.answer(call);
            } else if !self.wait_for_files() && is_done {
                return calls;
            }
        }
    }

    fn wait_for_files(&mut self) -> bool {
        let profile = self.fixture.browser.profiles.first_mut();
        let has_waited = profile.is_some_and(crate::profile::Profile::wait_for_accounts);
        if has_waited {
            self.fixture.profile(ProfileId::FIRST, ProfileEvent::Woken);
        }
        has_waited
    }

    fn answer(&mut self, call: AccountCall) {
        let event = match call {
            AccountCall::Unload(tab) => return self.fixture.tab(tab.0, TabEvent::Unloaded),
            AccountCall::Drop => return self.storage.clear(),
            AccountCall::Read(websites) => {
                let read = websites.into_iter().map(|domain| WebsiteData {
                    content: self.storage.get(&domain).cloned().unwrap_or_default(),
                    domain,
                    is_incomplete: false,
                });
                ProfileEvent::AccountsRead((!self.is_broken).then(|| read.collect()))
            }
            AccountCall::Replace(kept, added) => {
                self.storage.retain(|domain, _| kept.contains(domain));
                let added = added.into_iter().map(|data| (data.domain, data.content));
                self.storage.extend(added.filter(|_| !self.is_broken));
                let succeeded = !self.is_broken;
                ProfileEvent::AccountsReplaced { succeeded }
            }
        };
        self.fixture.profile(ProfileId::FIRST, event);
    }

    /// What the website stores in the second storage.
    fn sign_in(&mut self, content: &str) {
        self.storage
            .insert(Domain::of(SITE).unwrap(), content.to_owned());
    }

    fn signed_in(&self) -> Option<&str> {
        let content = self.storage.get(&Domain::of(SITE).unwrap());
        content
            .map(String::as_str)
            .filter(|content| !content.is_empty())
    }

    fn command(&mut self, command: &Value) {
        let command = json!({"type": "accounts", "command": command});
        self.fixture.send(&command);
    }

    fn add(&mut self, tab: u32, name: &str, first: Option<&str>) -> Vec<String> {
        self.command(&json!({"type": "add", "tab": tab, "name": name, "first": first}));
        self.settle()
    }

    fn switch(&mut self, tab: u32, account: u32) -> Vec<String> {
        self.command(&json!({"type": "use", "tab": tab, "account": account}));
        self.settle()
    }

    /// The name of the account in every tab, in brackets if it is paused.
    fn shown(&mut self) -> Vec<String> {
        self.fixture.take();
        self.fixture.send(&json!({"type": "ready"}));
        let state = self.fixture.take().1[0]["state"].clone();
        let tabs = state["tabs"].as_array().unwrap().iter();
        let names = tabs.map(|tab| {
            let account = &tab["account"];
            let name = account["name"].as_str().unwrap_or("-").to_owned();
            if account["paused"] == true {
                format!("({name})")
            } else {
                name
            }
        });
        names.collect()
    }

    fn question(&mut self, tab: usize) -> Value {
        self.fixture.take();
        self.fixture.send(&json!({"type": "ready"}));
        self.fixture.take().1[0]["state"]["tabs"][tab]["question"].clone()
    }

    /// Reads the question for a while and then answers it.
    fn reply(&mut self, tab: usize, answer: &str) -> Vec<String> {
        let id = self.question(tab)["id"].clone();
        let place = json!({"x": 0.0, "y": 0.0, "width": 9.0, "height": 9.0});
        let show = json!({"type": "showQuestion", "id": id, "place": place, "focus": false});
        self.fixture.send(&show);
        self.fixture
            .window(1, WindowEvent::PopupChanged { is_open: true });
        wait(500);
        let answer = json!({"type": "answerQuestion", "id": id, "answer": {"type": answer}});
        self.fixture.send(&answer);
        self.settle()
    }

    /// Stops when the engine should replace one account with another.
    fn settle_until_replacing(&mut self) {
        loop {
            let next = self.fixture.engine.0.borrow_mut().account_calls.pop_front();
            match next {
                Some(AccountCall::Replace(..)) => return,
                Some(call) => self.answer(call),
                None if self.wait_for_files() => {}
                None => self.fixture.tab(2, TabEvent::UseKnown { is_used: false }),
            }
        }
    }

    fn restart(self) -> Self {
        let folder = self.fixture.folder.clone();
        drop(self);
        let mut fixture = Fixture::start(folder, &[]);
        fixture.ready(ProfileId::FIRST);
        fixture.draw(1);
        let mut accounts = Self::new(fixture);
        accounts.settle();
        accounts
    }

    fn remind(&mut self, reminder: Reminder) {
        self.fixture
            .profile(ProfileId::FIRST, ProfileEvent::Reminded(reminder));
    }
}

#[test]
fn a_new_account_starts_empty_and_the_first_one_stays() {
    let mut fixture = Fixture::new();
    fixture.open(1, SITE);
    let mut accounts = Accounts::new(fixture);
    assert_eq!(accounts.shown(), ["-", "-"]);
    let calls = accounts.add(2, "Work", Some("Home"));
    let expected = "open https://a.example/ in 1 with an account";
    assert!(calls.iter().any(|call| call == expected), "{calls:?}");
    assert_eq!(accounts.signed_in(), None);
    assert_eq!(accounts.shown(), ["-", "Work"]);
}

#[test]
fn accounts_never_see_what_another_one_stored() {
    let mut accounts = Accounts::with_work();
    accounts.add(2, "Club", None);
    assert_eq!(accounts.signed_in(), None);
    accounts.sign_in("club");
    accounts.switch(2, WORK);
    assert_eq!(accounts.signed_in(), Some("work"));
    accounts.switch(2, CLUB);
    assert_eq!(accounts.signed_in(), Some("club"));
    let calls = accounts.switch(2, HOME);
    assert!(calls.contains(&format!("open {SITE} in 1")), "{calls:?}");
    assert_eq!(accounts.shown(), ["-", "Home"]);
}

#[test]
fn the_tabs_of_the_former_account_wait_for_a_click() {
    let mut accounts = Accounts::with_work();
    accounts.fixture.open(1, SITE);
    accounts.add(3, "Club", None);
    assert_eq!(accounts.shown(), ["-", "(Work)", "Club"]);
    accounts.sign_in("club");

    accounts
        .fixture
        .send(&json!({"type": "activateTab", "id": 2}));
    let calls = accounts.settle();
    assert!(calls.contains(&"unload 3".to_owned()), "{calls:?}");
    assert_eq!(calls.last().map(String::as_str), Some("show 2"));
    assert_eq!(accounts.signed_in(), Some("work"));
    assert_eq!(accounts.shown(), ["-", "Work", "(Club)"]);

    // Closing the visible tab is no reason to change the account.
    accounts.fixture.send(&json!({"type": "closeTab", "id": 2}));
    accounts.fixture.tab(2, TabEvent::Closed);
    let calls = accounts.settle();
    assert!(calls.contains(&"show nothing in 1".to_owned()), "{calls:?}");
    assert_eq!(accounts.shown(), ["-", "(Club)"]);
    accounts.fixture.send(&json!({"type": "reload", "id": 3}));
    accounts.settle();
    assert_eq!(accounts.signed_in(), Some("club"));
}

#[test]
fn meow_asks_before_something_is_lost() {
    let mut accounts = Accounts::with_work();
    accounts.used.push(2);
    accounts.add(2, "Club", None);
    let topic = json!({"type": "switchAccount", "from": "Work", "to": "Club"});
    assert_eq!(accounts.question(1)["topic"], topic);
    assert_eq!(accounts.signed_in(), Some("work"));
    let calls = accounts.reply(1, "decline");
    assert!(
        !calls.iter().any(|call| call.starts_with("unload")),
        "{calls:?}"
    );
    assert_eq!(accounts.shown(), ["-", "Work"]);

    accounts.add(2, "Club", None);
    accounts.reply(1, "accept");
    assert_eq!(accounts.signed_in(), None);
    assert_eq!(accounts.shown(), ["-", "Club"]);
}

#[test]
fn the_old_account_stays_if_something_fails() {
    let mut accounts = Accounts::with_work();
    accounts.is_broken = true;
    accounts.add(2, "Club", None);
    assert_eq!(accounts.signed_in(), Some("work"));
    assert_eq!(accounts.shown(), ["-", "Work"]);
    accounts.is_broken = false;
    accounts.remind(Reminder::SaveAccounts);
    assert_eq!(accounts.settle(), ["read what is not saved"]);
    accounts.remind(Reminder::SaveAccounts);
    assert!(accounts.settle().is_empty());
    accounts.switch(2, CLUB);
    accounts.sign_in("club");

    // The old one is saved, but nothing can take its place.
    accounts.command(&json!({"type": "use", "tab": 2, "account": WORK}));
    accounts.settle_until_replacing();
    let event = ProfileEvent::AccountsReplaced { succeeded: false };
    accounts.fixture.profile(ProfileId::FIRST, event);
    accounts.settle();
    assert_eq!(accounts.signed_in(), Some("club"));
    assert_eq!(accounts.shown(), ["-", "Club"]);
}

#[test]
fn accounts_return_after_a_restart() {
    let mut accounts = Accounts::with_work();
    accounts.remind(Reminder::SaveAccounts);
    accounts.settle();
    // What happens afterwards is lost with the power.
    accounts.sign_in("later");
    let mut accounts = accounts.restart();
    assert_eq!(accounts.shown(), ["Work"]);
    assert_eq!(accounts.signed_in(), Some("work"));
}

#[test]
fn the_profile_closes_after_the_accounts_are_saved() {
    let mut accounts = Accounts::with_work();
    accounts.sign_in("last");
    accounts.fixture.window(1, WindowEvent::Closed);
    let before = accounts.fixture.calls();
    assert!(
        !before.contains(&"close profile 1".to_owned()),
        "{before:?}"
    );
    let calls = accounts.settle();
    assert!(calls.contains(&"close profile 1".to_owned()), "{calls:?}");
    let accounts = accounts.restart();
    assert_eq!(accounts.signed_in(), Some("last"));
}

#[test]
fn a_removed_account_leaves_nothing_behind() {
    let mut accounts = Accounts::with_work();
    accounts.remind(Reminder::SaveAccounts);
    accounts.settle();
    let data = |accounts: &Accounts| {
        let folder = accounts.fixture.folder.path();
        let folder = folder.join("profiles/profile-1/Meow/accounts");
        std::fs::read_dir(folder).map_or(0, Iterator::count)
    };
    assert_eq!(data(&accounts), 2, "the key and one account");
    accounts.command(&json!({"type": "remove", "account": WORK}));
    let calls = accounts.settle();
    assert!(calls.contains(&format!("open {SITE} in 1")), "{calls:?}");
    assert_eq!((data(&accounts), accounts.signed_in()), (0, None));
    assert_eq!(accounts.shown(), ["-", "-"]);
}

#[test]
fn clearing_cookies_signs_all_accounts_out() {
    let mut accounts = Accounts::with_work();
    accounts.add(2, "Club", None);
    accounts.sign_in("club");
    let data = json!({"history": false, "cookies": true, "cache": false, "downloads": false});
    let clear = json!({"type": "clear", "span": "all", "data": data});
    let clear = json!({"type": "browsingData", "command": clear});
    accounts.fixture.send(&clear);
    accounts.settle();
    assert_eq!(accounts.signed_in(), None);
    assert_eq!(accounts.shown(), ["-", "Club"]);
    accounts.switch(2, WORK);
    assert_eq!(accounts.signed_in(), None);
}

#[test]
fn other_websites_open_without_the_account() {
    let mut accounts = Accounts::with_work();
    let leaves = |accounts: &Accounts, address: &str| {
        let browser = &accounts.fixture.browser;
        browser.leaves_account(TabId(2), SITE, address)
    };
    assert!(leaves(&accounts, "https://news.example/"));
    assert!(!leaves(&accounts, "https://b.a.example/"));
    let login = "https://login.example/?next=https://a.example/";
    assert!(!leaves(&accounts, login));

    // From now on, the website for signing in belongs to the account.
    accounts.fixture.visit_in(2, login);
    assert!(!leaves(&accounts, "https://login.example/"));
    for (address, storage) in [
        ("https://login.example/a", " with an account"),
        ("https://b.example/", ""),
    ] {
        let request = WindowEvent::PageRequested {
            address: address.to_owned(),
            place: PagePlace::Tab { foreground: false },
            source: Some(TabId(2)),
        };
        accounts.fixture.window(1, request);
        let calls = accounts.settle();
        assert_eq!(calls, [format!("open {address} in 1{storage}")]);
    }

    let navigate = json!({"type": "navigate", "id": 2, "input": "https://news.example/"});
    accounts.fixture.send(&navigate);
    let calls = accounts.settle();
    assert_eq!(calls[..2], ["unload 2", "open https://news.example/ in 1"]);
}
