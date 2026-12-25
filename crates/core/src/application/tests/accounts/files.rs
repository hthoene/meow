//! What is on the disk about accounts, also if it is damaged or left over.

use std::{fs, path::Path};

use serde_json::json;

use super::{Accounts, HOME, SITE, WORK};
use crate::{
    ProfileId, Reminder,
    application::tests::fixture::{Fixture, wait},
};

/// Where the profile has its own files.
const FILES: &str = "profiles/profile-1/Meow";
const LIST: &str = "accounts.json";

impl Accounts {
    /// Something happens to the files of the profile before Meow starts again.
    pub(super) fn restart_after(self, change: impl FnOnce(&Path)) -> Self {
        let folder = self.fixture.folder.clone();
        drop(self);
        change(&folder.path().join(FILES));
        let mut fixture = Fixture::start(folder, &[]);
        fixture.ready(ProfileId::FIRST);
        fixture.draw(1);
        let mut accounts = Self::new(fixture);
        accounts.settle();
        accounts
    }

    /// The files with what websites stored, and their key.
    fn files(&self) -> Vec<String> {
        files_in(&self.fixture.folder.path().join(FILES))
    }
}

fn files_in(profile: &Path) -> Vec<String> {
    let entries = fs::read_dir(profile.join("accounts"));
    let names = entries.into_iter().flatten();
    let mut names: Vec<_> = names
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort_unstable();
    names
}

fn with_saved_work() -> Accounts {
    let mut accounts = Accounts::with_work();
    accounts.remind(Reminder::SaveAccounts);
    accounts.settle();
    accounts
}

#[test]
fn a_removed_account_leaves_nothing_behind() {
    let mut accounts = Accounts::with_work();
    accounts.remind(Reminder::SaveAccounts);
    accounts.settle();
    assert_eq!(accounts.files(), [WORK.to_string(), "key".to_owned()]);
    accounts.command(&json!({"type": "remove", "account": WORK}));
    let calls = accounts.settle();
    assert!(calls.contains(&format!("open {SITE} in 1")), "{calls:?}");
    assert!(accounts.files().is_empty() && accounts.signed_in().is_none());
    assert_eq!(accounts.shown(), ["-", "-"]);
}

#[test]
fn a_new_account_never_gets_what_a_damaged_list_left() {
    let mut accounts = with_saved_work().restart_after(|files| {
        fs::write(files.join(LIST), "{").unwrap();
    });
    assert_eq!(accounts.shown(), ["-"]);
    let files = [WORK.to_string(), "key".to_owned()];
    assert_eq!(accounts.files(), files);
    let folder = accounts.fixture.folder.path().join(FILES);
    assert!(folder.join("accounts.json.damaged-1").exists());

    accounts.fixture.open(1, SITE);
    let tab = accounts.fixture.engine.0.borrow().last_tab;
    accounts.add(tab, "New", Some("First"));
    assert_eq!(accounts.signed_in(), None);
    accounts.sign_in("new");
    accounts.remind(Reminder::SaveAccounts);
    accounts.settle();
    let new = (WORK + 2).to_string();
    assert_eq!(accounts.files(), [files[0].clone(), new, files[1].clone()]);

    // The old one stays until the user clears everything.
    accounts.command(&json!({"type": "remove", "account": WORK + 2}));
    accounts.settle();
    let mut accounts = accounts.restart();
    assert_eq!(accounts.files(), files);
    let data = json!({"history": false, "cookies": true, "cache": false, "downloads": false});
    let clear = json!({"type": "clear", "span": "all", "data": data});
    let clear = json!({"type": "browsingData", "command": clear});
    accounts.fixture.send(&clear);
    accounts.settle();
    assert!(accounts.files().is_empty());
}

#[test]
fn a_number_never_returns_without_the_list() {
    let mut accounts = with_saved_work();
    accounts.command(&json!({"type": "remove", "account": WORK}));
    accounts.settle();
    wait(5000);
    let mut accounts = accounts.restart_after(|files| {
        fs::remove_file(files.join(LIST)).unwrap();
    });
    accounts.fixture.open(1, SITE);
    let tab = accounts.fixture.engine.0.borrow().last_tab;
    accounts.add(tab, "New", Some("First"));
    accounts.remind(Reminder::SaveAccounts);
    accounts.settle();
    assert_eq!(accounts.files()[0], (HOME + 6).to_string());
}

#[test]
fn a_removed_account_is_gone_after_the_next_start() {
    let accounts = with_saved_work();
    let folder = accounts.fixture.folder.path().join(FILES).join("accounts");
    let left = folder.with_file_name("left");
    fs::create_dir(&left).unwrap();
    for name in accounts.files() {
        fs::copy(folder.join(&name), left.join(&name)).unwrap();
    }
    let mut accounts = accounts;
    accounts.command(&json!({"type": "remove", "account": WORK}));
    accounts.settle();
    // The power failed before the files were gone.
    let accounts = accounts.restart_after(|_| fs::rename(&left, &folder).unwrap());
    let kept = accounts.fixture.folder.clone();
    drop(accounts);
    assert!(files_in(&kept.path().join(FILES)).is_empty());
}

#[test]
fn nothing_changes_while_the_list_is_out_of_reach() {
    let mut accounts = with_saved_work().restart_after(|files| {
        fs::rename(files.join(LIST), files.join("elsewhere")).unwrap();
        fs::create_dir(files.join(LIST)).unwrap();
    });
    let files = accounts.files();
    accounts.fixture.open(1, SITE);
    let tab = accounts.fixture.engine.0.borrow().last_tab;
    accounts.add(tab, "New", Some("First"));
    assert_eq!(accounts.shown(), ["-", "-"]);
    let accounts = accounts.restart_after(|profile| {
        fs::remove_dir(profile.join(LIST)).unwrap();
        fs::rename(profile.join("elsewhere"), profile.join(LIST)).unwrap();
    });
    assert_eq!(accounts.files(), files);
    let mut accounts = accounts;
    accounts.fixture.open(1, SITE);
    let menu = accounts.shown();
    assert!(menu.contains(&"Home".to_owned()), "{menu:?}");
}
