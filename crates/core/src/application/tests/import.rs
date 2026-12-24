//! Data from another browser.

use std::{fs, path::PathBuf};

use meow_other_browsers::Place;
use meow_ui_protocol::BrowserKind;
use serde_json::{Value, json};

use super::fixture::{Fixture, wait};
use crate::{Imported, ProfileEvent, file_opener::NEXT_FILE};

thread_local! {
    static PLACES: std::cell::RefCell<Vec<Place>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) fn places() -> Vec<Place> {
    PLACES.with_borrow(Clone::clone)
}

const NOW: u64 = 1_000_000_000_000;

fn command(fixture: &mut Fixture, command: &Value) {
    fixture.send(&json!({"type": "import", "command": command}));
}

/// The messages of this type.
fn messages(fixture: &Fixture, kind: &str) -> Vec<Value> {
    let messages = fixture.take().1.into_iter();
    messages.filter(|message| message["type"] == kind).collect()
}

fn find_browsers(fixture: &mut Fixture) -> Value {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let folder = folder.join("../other-browsers/fixtures/chrome");
    let kind = BrowserKind::Chrome;
    PLACES.set(vec![Place { kind, folder }]);
    command(fixture, &json!({"type": "findBrowsers"}));
    fixture.wait_for_import();
    messages(fixture, "otherProfilesFound").remove(0)["profiles"].take()
}

fn import(fixture: &mut Fixture, from: &Value) -> Value {
    let start = json!({
        "type": "start", "from": from, "bookmarks": true, "history": true, "passwords": false,
    });
    command(fixture, &start);
    fixture.wait_for_import();
    fixture.wait_for_import();
    if from.is_u64() {
        fixture.wait_for_history();
    }
    messages(fixture, "importFinished").remove(0)["result"].take()
}

#[test]
fn a_second_import_finds_nothing_new() {
    let mut fixture = Fixture::new();
    wait(NOW - 1_000_000_000);
    let profiles = find_browsers(&mut fixture);
    let mut profiles = profiles.as_array().unwrap().iter();
    let home = &profiles.find(|profile| profile["name"] == "Home").unwrap()["id"];
    let done = |added, kept, left_out: u32| json!({"type": "done", "added": added, "kept": kept, "leftOut": left_out});
    let expected = json!({"bookmarks": done(3, 0, 1), "history": done(2, 0, 0), "passwords": null});
    assert_eq!(import(&mut fixture, home), expected);
    let folder = fixture.folder.path().join("profiles/profile-1/Meow");
    let expected = json!({"bookmarks": done(0, 3, 1), "history": done(0, 2, 0), "passwords": null});
    assert_eq!(import(&mut fixture, home), expected);

    drop(fixture.browser);
    let stored = fs::read_to_string(folder.join("bookmarks.json")).unwrap();
    let stored: Value = serde_json::from_str(&stored).unwrap();
    let names = stored["entries"].as_array().unwrap().iter();
    let names: Vec<_> = names.map(|entry| entry["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["Trains", "Food", "Bread", "Other bookmarks", "Sky"]);
    let history = fs::read_to_string(folder.join("history.jsonl")).unwrap();
    assert_eq!(history.matches("https://trains.example/").count(), 1);
}

#[test]
fn a_browser_that_is_gone_is_a_problem_and_no_silence() {
    let mut fixture = Fixture::new();
    let failed = json!({"type": "failed", "problem": "unreadable"});
    let expected = json!({"bookmarks": failed, "history": failed, "passwords": null});
    assert_eq!(import(&mut fixture, &Value::Null), expected);
}

#[test]
fn only_the_engine_gets_the_file_with_passwords() {
    let mut fixture = Fixture::new();
    NEXT_FILE.set(Some(PathBuf::from("/home/user/Passwords.csv")));
    command(&mut fixture, &json!({"type": "choosePasswordFile"}));
    fixture.wait_for_import();
    let chosen = messages(&fixture, "passwordFileChosen");
    assert_eq!(chosen[0]["name"], "Passwords.csv");
    let start = json!({
        "type": "start", "from": null, "bookmarks": false, "history": false, "passwords": true,
    });
    command(&mut fixture, &start);
    let profile = fixture.engine.0.borrow().profiles[0].id;
    let (calls, messages) = fixture.take();
    assert_eq!(calls, [format!("import Passwords.csv in {}", profile.0)]);
    assert!(messages.is_empty());
    let imported = Imported::Done {
        added: 4,
        kept: 1,
        left_out: 0,
    };
    fixture.profile(profile, ProfileEvent::PasswordsImported(imported));
    assert_eq!(fixture.told("importFinished"), [1]);
}
