//! Add-ons for Meow itself, from the file to the last trace.

use std::{fs, path::PathBuf, rc::Rc, sync::atomic::Ordering, thread, time::Duration};

use serde_json::{Value, json};
use tempfile::TempDir;

use super::fixture::Fixture;
use crate::{
    ProfileEvent, ProfileId,
    add_ons::testing::{WORK, pack},
    file_opener::NEXT_FILE,
};

const ID: &str = "example.notes";

fn wake(fixture: &mut Fixture) {
    fixture.profile(ProfileId(1), ProfileEvent::Woken);
}

fn state(fixture: &mut Fixture) -> Value {
    fixture.take();
    fixture.send(&json!({"type": "ready"}));
    fixture.take().1[0]["state"].clone()
}

/// Goes on once the threads of add-ons have done what the state has to show.
fn wait_until(fixture: &mut Fixture, is_done: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..500 {
        wake(fixture);
        let state = state(fixture);
        if is_done(&state) {
            return state;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("nothing happened");
}

/// Chooses a file with this content and returns what the interface hears.
fn choose(fixture: &mut Fixture, content: &[u8]) -> Value {
    let file = fixture.folder.path().join("chosen.meow");
    fs::write(&file, content).unwrap();
    NEXT_FILE.set(Some(file));
    fixture.take();
    fixture.send(&json!({"type": "chooseAddOn"}));
    wake(fixture);
    last_installation(fixture)
}

fn last_installation(fixture: &Fixture) -> Value {
    let messages = fixture.take().1.into_iter();
    let mut messages = messages.filter(|message| message["type"] == "addOnInstallationChanged");
    messages.next_back().unwrap()["installation"].clone()
}

fn accept(fixture: &mut Fixture, installation: &Value) {
    let number = &installation["offer"]["number"];
    fixture.send(&json!({"type": "acceptAddOn", "number": number}));
}

fn install(fixture: &mut Fixture, changes: &Value) {
    let offered = choose(fixture, &pack(changes, &[]));
    accept(fixture, &offered);
    let version = changes.get("version").cloned().unwrap_or(json!("1.0"));
    wait_until(fixture, |state| state["addOns"][0]["version"] == version);
}

fn own_folder(folder: &TempDir) -> PathBuf {
    folder.path().join("profiles/profile-1/Meow")
}

/// Waits for the add-on to write down its starts.
fn starts(folder: &TempDir, count: usize) -> Vec<String> {
    let values = own_folder(folder).join("modules").join(ID).join("values");
    for _ in 0..500 {
        let files = fs::read_dir(&values).into_iter().flatten().flatten();
        let text = files.filter_map(|file| fs::read_to_string(file.path()).ok());
        let found = text.max_by_key(String::len).unwrap_or_default();
        let found: Vec<_> = found.split_terminator(';').map(str::to_owned).collect();
        if found.len() == count {
            return found;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("the add-on did not start {count} times");
}

#[test]
fn nothing_happens_before_the_user_agrees_to_exactly_this_file() {
    let mut fixture = Fixture::new();
    let offered = choose(&mut fixture, &pack(&json!({}), &[]));
    assert_eq!(offered["offer"]["name"], "Notes");
    assert_eq!(offered["offer"]["author"], "Someone");
    assert_eq!(
        offered["offer"]["access"]["permissions"],
        json!(["controlTabs"])
    );
    assert_eq!(offered["offer"]["replaces"], Value::Null);
    assert_eq!(state(&mut fixture)["addOns"], json!([]));
    assert!(!own_folder(&fixture.folder).join("add-ons").exists());

    // The file changes while the question is open.
    let file = fixture.folder.path().join("chosen.meow");
    fs::write(file, pack(&json!({"permissions": ["pages"]}), &[])).unwrap();
    fixture.send(&json!({"type": "acceptAddOn", "number": 99}));
    assert_eq!(state(&mut fixture)["addOnInstallation"]["type"], "offered");
    accept(&mut fixture, &offered);
    let state = wait_until(&mut fixture, |state| state["addOns"] != json!([]));

    assert_eq!(state["addOns"][0]["state"], "running");
    assert_eq!(
        state["addOns"][0]["access"]["permissions"],
        json!(["controlTabs"])
    );
    assert_eq!(state["moduleButtons"][0]["title"], "Open notes");
    let settings = state["modules"].as_array().unwrap().iter();
    let mut settings = settings.filter(|module| module["id"] == ID);
    assert_eq!(settings.next().unwrap()["area"], "addOn");
    assert_eq!(starts(&fixture.folder, 1), ["Installed"]);
}

#[test]
fn a_declined_add_on_is_forgotten() {
    let mut fixture = Fixture::new();
    let offered = choose(&mut fixture, &pack(&json!({}), &[]));
    let number = &offered["offer"]["number"];
    fixture.send(&json!({"type": "declineAddOn", "number": number}));
    assert_eq!(last_installation(&fixture)["type"], "idle");
    accept(&mut fixture, &offered);
    assert_eq!(state(&mut fixture)["addOnInstallation"]["type"], "idle");

    // Nothing is chosen in the dialog.
    fixture.send(&json!({"type": "chooseAddOn"}));
    wake(&mut fixture);
    assert_eq!(last_installation(&fixture)["type"], "idle");
}

#[test]
fn every_problem_has_its_own_message() {
    let mut fixture = Fixture::new();
    let mut whole = pack(&json!({}), &[]);
    whole.pop();
    for (content, problem) in [
        (whole, "invalid"),
        (b"PK".to_vec(), "invalid"),
        (vec![0; (32 << 20) + 1], "tooLarge"),
        (pack(&json!({}), &["incompatible.txt"]), "needsNewerMeow"),
        (
            pack(&json!({"requires": ["telepathy"]}), &[]),
            "needsNewerMeow",
        ),
        (pack(&json!({"id": "silent"}), &[]), "idTaken"),
        (pack(&json!({"id": "settings"}), &[]), "idTaken"),
        (pack(&json!({"id": "meow"}), &[]), "idTaken"),
    ] {
        let answer = choose(&mut fixture, &content);
        assert_eq!(answer, json!({"type": "failed", "problem": problem}));
    }
    NEXT_FILE.set(Some(fixture.folder.path().to_owned()));
    fixture.send(&json!({"type": "chooseAddOn"}));
    wake(&mut fixture);
    assert_eq!(last_installation(&fixture)["problem"], "unreadable");
    // It is over with the message.
    assert_eq!(state(&mut fixture)["addOnInstallation"]["type"], "idle");
}

#[test]
fn an_update_keeps_the_data_and_names_new_permissions() {
    let mut fixture = Fixture::new();
    install(&mut fixture, &json!({}));
    starts(&fixture.folder, 1);
    fixture.send(&json!({
        "type": "setModuleSetting", "module": ID, "key": "large", "value": true,
    }));

    let wanted = json!({
        "version": "1.10", "permissions": ["tabs", "pages"], "sites": ["https://example.org/*"],
    });
    let offered = choose(&mut fixture, &pack(&wanted, &[]));
    let replaces = &offered["offer"]["replaces"];
    assert_eq!(
        (&replaces["version"], &replaces["order"]),
        (&json!("1.0"), &json!("newer"))
    );
    assert_eq!(replaces["added"]["permissions"], json!(["changePages"]));
    assert_eq!(replaces["added"]["sites"], json!(["example.org"]));
    accept(&mut fixture, &offered);
    let state = wait_until(&mut fixture, |state| {
        state["addOns"][0]["version"] == "1.10"
    });

    assert_eq!(state["addOns"].as_array().unwrap().len(), 1);
    let settings = state["modules"].as_array().unwrap().iter();
    let mut settings = settings.filter(|module| module["id"] == ID);
    assert_eq!(settings.next().unwrap()["settings"][0]["value"], true);
    let expected = ["Installed", "Updated { from: \"1.0\" }"];
    assert_eq!(starts(&fixture.folder, 2), expected);

    let older = choose(&mut fixture, &pack(&json!({"version": "1.9"}), &[]));
    assert_eq!(older["offer"]["replaces"]["order"], "older");
}

#[test]
fn a_switched_off_add_on_stays_off_after_a_restart_and_an_update() {
    let mut fixture = Fixture::new();
    install(&mut fixture, &json!({}));
    starts(&fixture.folder, 1);
    fixture.send(&json!({"type": "setAddOnEnabled", "id": ID, "enabled": false}));
    let off = state(&mut fixture);
    assert_eq!(off["addOns"][0]["state"], "off");
    assert_eq!(off["moduleButtons"], json!([]));
    install(&mut fixture, &json!({"version": "2.0"}));
    assert_eq!(state(&mut fixture)["addOns"][0]["state"], "off");

    let folder = Rc::clone(&fixture.folder);
    drop(fixture);
    let mut fixture = Fixture::start(Rc::clone(&folder), &[]);
    fixture.ready(ProfileId(1));
    fixture.draw(1);
    assert_eq!(state(&mut fixture)["addOns"][0]["state"], "off");
    fixture.send(&json!({"type": "setAddOnEnabled", "id": ID, "enabled": true}));
    assert_eq!(state(&mut fixture)["addOns"][0]["state"], "running");
    assert_eq!(starts(&folder, 2).len(), 2);
}

#[test]
fn an_add_on_that_broke_down_can_be_started_again() {
    let mut fixture = Fixture::new();
    let offered = choose(&mut fixture, &pack(&json!({}), &["crash.txt"]));
    accept(&mut fixture, &offered);
    let failed = |state: &Value| state["addOns"][0]["state"] == "failed";
    let state = wait_until(&mut fixture, failed);
    assert_eq!(state["moduleButtons"], json!([]));

    fixture.send(&json!({"type": "restartAddOn", "id": ID}));
    fixture.take();
    wait_until(&mut fixture, failed);
    install(&mut fixture, &json!({"version": "2.0"}));
    assert_eq!(starts(&fixture.folder, 1).len(), 1);
}

#[test]
fn a_removed_add_on_leaves_nothing_behind() {
    let mut fixture = Fixture::new();
    install(&mut fixture, &json!({}));
    starts(&fixture.folder, 1);
    fixture.send(&json!({
        "type": "setModuleSetting", "module": ID, "key": "large", "value": true,
    }));
    fixture.send(&json!({"type": "removeAddOn", "id": ID}));
    let state = state(&mut fixture);
    assert_eq!(state["addOns"], json!([]));
    assert_eq!(state["moduleButtons"], json!([]));

    let folder = Rc::clone(&fixture.folder);
    // The last changes are on the disk after that.
    drop(fixture);
    let own = own_folder(&folder);
    assert_eq!(fs::read_dir(own.join("add-ons")).unwrap().count(), 0);
    assert!(!own.join("modules").join(ID).exists());
    let settings = fs::read_to_string(own.join("settings.json")).unwrap();
    assert!(!settings.contains(ID), "{settings}");
}

#[test]
fn an_add_on_stops_at_once_however_much_is_waiting_for_it() {
    let mut fixture = Fixture::new();
    let offered = choose(&mut fixture, &pack(&json!({}), &["busy.txt"]));
    accept(&mut fixture, &offered);
    let work = || WORK.load(Ordering::Relaxed);
    wait_until(&mut fixture, |_| work() > 0);

    fixture.send(&json!({"type": "removeAddOn", "id": ID}));
    thread::sleep(Duration::from_millis(100));
    let done = work();
    thread::sleep(Duration::from_millis(100));
    assert_eq!(work(), done);
}

#[test]
fn an_add_on_opens_only_websites() {
    let mut fixture = Fixture::new();
    let offered = choose(&mut fixture, &pack(&json!({}), &["escape.txt"]));
    accept(&mut fixture, &offered);
    let mut opened = Vec::new();
    for _ in 0..500 {
        wake(&mut fixture);
        let calls = fixture.take().0.into_iter();
        opened.extend(calls.filter(|call| call.contains(':')));
        if opened.len() >= 2 {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let expected = [
        "open https://example.org/ in 1",
        "navigate 1 https://example.org/",
    ];
    assert_eq!(opened, expected);
}
