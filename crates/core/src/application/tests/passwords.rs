//! Profiles with a password: opening, protecting, changing and deleting them.

use std::{fs, path::Path};

use serde_json::{Value, json};

use super::{
    fixture::{Fixture, PASSWORD},
    profiles::SECOND,
};
use crate::{ProfileEvent, ProfileId, WindowEvent};

const RIGHT: &str = PASSWORD;
const TEMPORARY: ProfileId = ProfileId(u32::MAX);

impl Fixture {
    /// Sends a command and waits for its work in the background.
    fn send_and_wait(&mut self, window: u32, command: &Value) {
        self.send_from(window, command);
        self.browser.wait_for_background();
    }

    /// A window of the first profile, and a second profile with a password, also with a window.
    fn with_protected_profile() -> Self {
        let mut fixture = Self::new();
        let command = json!({"type": "createProfile", "look": {"name": "Work"}, "password": RIGHT});
        fixture.send_and_wait(1, &command);
        assert_eq!(
            fixture.password_answer(),
            json!({"type": "passwordAnswered", "action": "create", "problem": null})
        );
        fixture.ready(SECOND);
        fixture.draw(2);
        fixture.take();
        fixture
    }

    fn password_answer(&self) -> Value {
        self.last("passwordAnswered")
    }

    /// What the small window shows.
    fn step(&self) -> Value {
        self.last("profileChoice")["choice"]["step"].clone()
    }

    fn last(&self, kind: &str) -> Value {
        let (_, messages) = self.take();
        let mut messages = messages.into_iter().rev();
        messages.find(|message| message["type"] == kind).unwrap()
    }

    fn release(&mut self, profile: ProfileId) {
        self.profile(profile, ProfileEvent::Released { is_in_use: false });
        self.browser.wait_for_background();
    }
}

fn contains(folder: &Path, text: &str) -> bool {
    fs::read_dir(folder).unwrap().any(|entry| {
        let path = entry.unwrap().path();
        let has_name = path.to_string_lossy().contains(text);
        has_name
            || if path.is_dir() {
                contains(&path, text)
            } else {
                String::from_utf8_lossy(&fs::read(&path).unwrap()).contains(text)
            }
    })
}

#[test]
fn a_locked_profile_opens_only_with_its_password() {
    let mut fixture = Fixture::with_protected_profile();
    let privacy = json!({"cookieExceptions": ["secret.example"]});
    fixture.send_from(2, &json!({"type": "setPrivacy", "privacy": privacy}));
    fixture.send_from(
        2,
        &json!({"type": "setAppearance", "appearance": {"mode": "light"}}),
    );

    let mut fixture = fixture.restart(&["--profile=2", "https://a.example/"]);
    assert!(!contains(fixture.folder.path(), "secret.example"));
    assert_eq!(fixture.engine.0.borrow().profiles.len(), 1);
    fixture.ready(TEMPORARY);
    fixture.send(&json!({"type": "ready"}));
    let choice = fixture.last("profileChoice")["choice"].clone();
    assert_eq!(choice["protected"], json!([2]));
    assert_eq!(choice["profiles"][1]["look"]["name"], "Work");
    assert_eq!(choice["appearance"]["mode"], "dark");
    let step = |is_checking: bool, problem: Value| {
        json!({"type": "password", "profile": 2, "isChecking": is_checking,
            "problem": problem})
    };
    assert_eq!(choice["step"], step(false, Value::Null));

    let unlock = |password: &str| json!({"type": "unlockProfile", "id": 2, "password": password});
    fixture.send(&unlock("wrong"));
    assert_eq!(fixture.step(), step(true, Value::Null));
    fixture.browser.wait_for_background();
    assert_eq!(fixture.step(), step(false, "wrong".into()));
    // Links wait for the password as well.
    fixture.relaunch(&["https://b.example/"]);
    fixture.send_and_wait(1, &unlock(RIGHT));
    assert!(fixture.calls().contains(&"close window 1".to_owned()));
    fixture.window(1, WindowEvent::Closed);
    fixture.ready(SECOND);
    fixture.draw(2);
    let calls = fixture.calls();
    for address in ["a", "b"] {
        assert!(calls.contains(&format!("open https://{address}.example/ in 2")));
    }
    fixture.send_from(2, &json!({"type": "ready"}));
    let state = fixture.take().1[0]["state"].clone();
    assert_eq!(state["appearance"]["mode"], "light");
    assert_eq!(
        state["privacy"]["cookieExceptions"],
        json!(["secret.example"])
    );
}

#[test]
fn a_question_for_a_password_leads_back_to_the_list() {
    let mut fixture = Fixture::with_protected_profile();
    let options = json!({"first": {"type": "ask"}, "button": "always"});
    fixture.send(&json!({"type": "setProfileOptions", "options": options}));
    let mut fixture = fixture.restart(&["https://a.example/"]);
    fixture.ready(TEMPORARY);
    fixture.send(&json!({"type": "ready"}));
    fixture.send(&json!({"type": "switchProfile", "id": 2}));
    assert_eq!(fixture.step()["type"], "password");
    fixture.send(&json!({"type": "leaveQuestion"}));
    assert_eq!(fixture.step()["type"], "choose");
    fixture.send(&json!({"type": "switchProfile", "id": 1}));
    fixture.ready(ProfileId::FIRST);
    let calls = fixture.calls();
    assert!(calls.contains(&"open https://a.example/ in 2".to_owned()));
}

#[test]
fn an_open_profile_is_protected_and_returns_with_its_tabs() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "navigate", "id": 1, "input": "https://secret.example/"}));
    let address = crate::TabChange::Address("https://secret.example/".to_owned());
    fixture.tab(1, crate::TabEvent::Changed(address));
    fixture.take();
    let protect = json!({"type": "protectProfile", "id": 1, "password": RIGHT});
    fixture.send(&protect);
    assert_eq!(fixture.password_answer()["problem"], Value::Null);
    fixture.ready(TEMPORARY);
    fixture.window(1, WindowEvent::Closed);
    let calls = fixture.calls();
    assert_eq!(
        calls[calls.len() - 2..],
        ["close profile 1", "await release of 1"]
    );
    assert!(contains(fixture.folder.path(), "secret.example"));
    // Links have to wait.
    fixture.relaunch(&["https://b.example/"]);
    fixture.release(ProfileId::FIRST);
    assert!(!contains(fixture.folder.path(), "secret.example"));
    fixture.ready(ProfileId::FIRST);
    fixture.send_from(3, &json!({"type": "ready"}));
    let state = fixture.last("snapshot")["state"].clone();
    assert_eq!(state["profiles"]["protected"], json!([1]));
    assert_eq!(state["tabs"][0]["url"], "https://secret.example/");
    assert_eq!(state["tabs"].as_array().unwrap().len(), 2);

    // Without the right password, not even the windows close.
    fixture.send_and_wait(
        3,
        &json!({"type": "unprotectProfile", "id": 1, "current": "x"}),
    );
    assert_eq!(fixture.password_answer()["problem"], "wrong");
    fixture.send_and_wait(
        3,
        &json!({"type": "unprotectProfile", "id": 1, "current": RIGHT}),
    );
    assert_eq!(fixture.password_answer()["problem"], Value::Null);
    fixture.window(3, WindowEvent::Closed);
    fixture.release(ProfileId::FIRST);
    assert!(contains(fixture.folder.path(), "secret.example"));
}

#[test]
fn meow_restarts_if_the_engine_cannot_close_a_profile() {
    let mut fixture = Fixture::new();
    let look = json!({"name": "Work"});
    fixture.send(&json!({"type": "createProfile", "look": look, "password": null}));
    fixture.ready(SECOND);
    fixture.engine.0.borrow_mut().kept = Some("profile-1".into());
    fixture.send(&json!({"type": "ready"}));
    assert_eq!(
        fixture.last("snapshot")["state"]["profiles"]["needsRestart"],
        1
    );
    fixture.send(&json!({"type": "protectProfile", "id": 1, "password": RIGHT}));
    let calls = fixture.calls();
    assert!(
        calls
            .iter()
            .any(|call| call.starts_with("restart Some(Protection"))
    );
    assert!(calls.contains(&"close window 1".to_owned()));
    assert!(calls.contains(&"close window 2".to_owned()));

    let mut fixture = fixture.restart(&["--protect-profile=1"]);
    fixture.browser.wait_for_background();
    fixture.ready(ProfileId::FIRST);
    fixture.ready(SECOND);
    let calls = fixture.calls();
    for id in 1..=2 {
        assert!(calls.contains(&format!("open window in {id}")));
    }
    let folders = fixture.folders();
    assert!(folders.protected(ProfileId::FIRST).exists());
    assert!(!folders.protected(SECOND).exists());
}

#[test]
fn a_password_that_could_not_be_handed_over_is_refused() {
    let mut fixture = Fixture::new();
    let password = "x".repeat(1025);
    fixture.send(&json!({"type": "protectProfile", "id": 1, "password": password}));
    assert_eq!(fixture.password_answer()["problem"], "failed");
    assert!(!fixture.calls().contains(&"close window 1".to_owned()));
}

#[test]
fn a_page_that_stays_open_keeps_the_profile_as_it_was() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "protectProfile", "id": 1, "password": RIGHT}));
    fixture.ready(TEMPORARY);
    fixture.calls();
    fixture.send(&json!({"type": "newTab"}));
    assert!(fixture.calls().contains(&"close window 2".to_owned()));
    fixture.window(1, WindowEvent::Closed);
    assert!(!fixture.calls().contains(&"await release of 1".to_owned()));
}

#[test]
fn a_failed_conversion_opens_the_profile_as_it_was() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "protectProfile", "id": 1, "password": RIGHT}));
    fixture.ready(TEMPORARY);
    fixture.window(1, WindowEvent::Closed);
    fixture.profile(ProfileId::FIRST, ProfileEvent::Released { is_in_use: true });
    let step = fixture.step();
    assert_eq!(
        step,
        json!({"type": "failed", "profile": 1, "action": "protect", "problem": "failed"})
    );
    fixture.ready(ProfileId::FIRST);
    assert!(fixture.calls().contains(&"open window in 1".to_owned()));
}

#[test]
fn closing_a_failure_leads_to_the_question_behind_it() {
    let mut fixture = Fixture::with_protected_profile();
    let unprotect = json!({"type": "unprotectProfile", "id": 2, "current": RIGHT});
    fixture.send_and_wait(2, &unprotect);
    fixture.ready(TEMPORARY);
    fixture.window(2, WindowEvent::Closed);
    fixture.profile(SECOND, ProfileEvent::Released { is_in_use: true });
    fixture.draw(3);
    assert_eq!(fixture.step()["type"], "failed");
    fixture.send_from(3, &json!({"type": "closeWindow"}));
    assert_eq!(fixture.step()["type"], "password");
    fixture.send_from(3, &json!({"type": "closeWindow"}));
    assert!(fixture.calls().contains(&"close window 3".to_owned()));
}

#[test]
fn a_password_can_change_and_is_not_needed_for_deleting() {
    let mut fixture = Fixture::with_protected_profile();
    let change = |current: &str| json!({"type": "changePassword", "id": 2, "current": current, "new": "new"});
    fixture.send_and_wait(1, &change("wrong"));
    assert_eq!(fixture.password_answer()["problem"], "wrong");
    fixture.send_and_wait(1, &change(RIGHT));
    assert_eq!(fixture.password_answer()["problem"], Value::Null);

    let mut fixture = fixture.restart(&["--profile=1"]);
    fixture.ready(ProfileId::FIRST);
    fixture.draw(1);
    fixture.send(&json!({"type": "switchProfile", "id": 2}));
    fixture.ready(TEMPORARY);
    for (password, is_right) in [(RIGHT, false), ("new", true)] {
        let unlock = json!({"type": "unlockProfile", "id": 2, "password": password});
        fixture.calls();
        fixture.send_and_wait(2, &unlock);
        assert_eq!(
            fixture.calls().contains(&"close window 2".to_owned()),
            is_right
        );
    }

    let mut fixture = fixture.restart(&["--profile=1"]);
    fixture.ready(ProfileId::FIRST);
    fixture.send(&json!({"type": "deleteProfile", "id": 2}));
    let folder = fixture.folder.path().join("protected");
    let _fixture = fixture.restart(&[]);
    assert_eq!(fs::read_dir(folder).unwrap().count(), 0);
}

#[test]
fn a_forgotten_password_does_not_lock_the_user_out() {
    let mut fixture = Fixture::with_protected_profile();
    let options = json!({"first": {"type": "fixed", "id": 2}, "button": "always"});
    fixture.send(&json!({"type": "setProfileOptions", "options": options}));
    let mut fixture = fixture.restart(&["https://a.example/"]);
    fixture.ready(TEMPORARY);
    let delete = |id: u32| json!({"type": "deleteProfile", "id": id});
    // Only the list offers it, and only for profiles with a password.
    fixture.send(&delete(2));
    fixture.send(&json!({"type": "leaveQuestion"}));
    fixture.send(&delete(1));
    let choice = fixture.last("profileChoice")["choice"].clone();
    assert_eq!(choice["step"]["type"], "choose");
    assert_eq!(choice["profiles"].as_array().unwrap().len(), 2);

    fixture.send(&delete(2));
    let choice = fixture.last("profileChoice")["choice"].clone();
    assert_eq!(choice["step"]["type"], "choose");
    assert_eq!(choice["suggested"], 1);
    assert_eq!(choice["profiles"].as_array().unwrap().len(), 1);
    fixture.send(&json!({"type": "switchProfile", "id": 1}));
    fixture.ready(ProfileId::FIRST);
    let calls = fixture.calls();
    assert!(calls.contains(&"close window 1".to_owned()));
    assert!(calls.contains(&"open https://a.example/ in 2".to_owned()));

    let mut fixture = fixture.restart(&[]);
    fixture.ready(ProfileId::FIRST);
    assert!(fixture.calls().contains(&"open window in 1".to_owned()));
    assert!(!fixture.folders().has_data(SECOND));
}

#[test]
fn a_new_profile_replaces_the_only_one() {
    let mut fixture = Fixture::with_protected_profile();
    fixture.send_from(2, &json!({"type": "deleteProfile", "id": 1}));
    let protected = fixture.folder.path().join("protected");
    let mut fixture = fixture.restart(&["https://a.example/"]);
    fs::create_dir(protected.join("profile-2.old")).unwrap();
    fixture.ready(TEMPORARY);
    fixture.send(&json!({"type": "leaveQuestion"}));
    fixture.take();
    fixture.send(&json!({"type": "deleteProfile", "id": 2}));
    assert!(fixture.calls().contains(&"close window 1".to_owned()));
    fixture.window(1, WindowEvent::Closed);
    fixture.ready(ProfileId(3));
    let calls = fixture.calls();
    assert!(calls.contains(&"open https://a.example/ in 2".to_owned()));

    let mut fixture = fixture.restart(&[]);
    fixture.ready(ProfileId(3));
    assert!(fixture.calls().contains(&"open window in 3".to_owned()));
    assert!(!fixture.folders().has_data(SECOND));
    assert_eq!(fs::read_dir(protected).unwrap().count(), 0);
}
