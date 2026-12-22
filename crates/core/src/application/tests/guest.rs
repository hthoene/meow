//! Windows for a guest.

use std::{fs, rc::Rc};

use serde_json::{Value, json};

use super::{
    fixture::Fixture,
    profiles::{SECOND, TEMPORARY, two_open_profiles},
};
use crate::{ProfileId, WindowEvent};

/// Window 3 belongs to a guest, whom the second profile let in.
fn with_guest() -> Fixture {
    let mut fixture = two_open_profiles();
    let appearance = json!({"mode": "pitchBlack", "language": "de"});
    fixture.send_from(
        2,
        &json!({"type": "setAppearance", "appearance": appearance}),
    );
    fixture.focus(2);
    fixture.send_from(2, &json!({"type": "openGuestWindow"}));
    fixture.ready(TEMPORARY);
    fixture.draw(3);
    fixture.take();
    fixture
}

fn state_of(fixture: &mut Fixture, window: u32) -> Value {
    fixture.take();
    fixture.send_from(window, &json!({"type": "ready"}));
    fixture.take().1[0]["state"].clone()
}

#[test]
fn a_guest_sees_the_appearance_but_no_profile() {
    let mut fixture = with_guest();
    let state = state_of(&mut fixture, 3);
    assert_eq!(state["appearance"]["mode"], "pitchBlack");
    assert_eq!(state["appearance"]["language"], "de");
    assert_eq!(state["profiles"]["current"], Value::Null);
    assert_eq!(state["profiles"]["all"], json!([]));

    fixture.send_from(2, &json!({"type": "openGuestWindow"}));
    assert_eq!(fixture.calls(), ["close popup in 2", "focus window 3"]);
}

#[test]
fn a_guest_changes_nothing_for_others() {
    let mut fixture = with_guest();
    let before = state_of(&mut fixture, 1);
    for command in [
        json!({"type": "switchProfile", "id": 1}),
        json!({"type": "createProfile", "look": {}}),
        json!({"type": "changeProfile", "id": 1, "look": {"name": "x"}}),
        json!({"type": "deleteProfile", "id": 2}),
        json!({"type": "setProfileOptions", "options": {"button": "never"}}),
        json!({"type": "setUpdateSettings", "settings": {"mode": "off"}}),
        json!({"type": "restartToUpdate"}),
        json!({"type": "chooseAddOn"}),
        json!({"type": "removeAddOn", "id": "x"}),
    ] {
        fixture.send_from(3, &command);
        assert!(fixture.calls().is_empty(), "{command}");
    }
    let privacy = json!({"secureDns": "off", "blockThirdPartyCookies": false});
    fixture.send_from(3, &json!({"type": "setPrivacy", "privacy": privacy}));
    assert_eq!(fixture.told("privacyChanged"), [3]);
    fixture.send_from(3, &json!({"type": "setAppearance", "appearance": {}}));
    assert_eq!(state_of(&mut fixture, 1), before);
    let state = state_of(&mut fixture, 3);
    assert_eq!(state["privacy"]["secureDns"], "automatic");
    assert_eq!(state["privacy"]["blockThirdPartyCookies"], false);

    // The next guest starts from the beginning.
    fixture.window(3, WindowEvent::Closed);
    fixture.send_from(2, &json!({"type": "openGuestWindow"}));
    fixture.ready(ProfileId(TEMPORARY.0 - 1));
    let state = state_of(&mut fixture, 4);
    assert_eq!(state["privacy"]["blockThirdPartyCookies"], true);
    assert_eq!(state["appearance"]["mode"], "pitchBlack");
}

#[test]
fn a_start_as_guest_looks_like_the_last_profile() {
    let mut fixture = with_guest();
    fixture.focus(2);
    let folder = Rc::clone(&fixture.folder);
    drop(fixture);
    let mut fixture = Fixture::start(Rc::clone(&folder), &["--profile=temporary"]);
    fixture.ready(TEMPORARY);
    let state = state_of(&mut fixture, 1);
    assert_eq!(state["appearance"]["mode"], "pitchBlack");
    drop(fixture);
    // A guest is never the last profile.
    let fixture = Fixture::start(folder, &[]);
    assert_eq!(fixture.engine.0.borrow().profiles[0].id, SECOND);
}

#[test]
fn what_a_guest_left_in_a_crash_disappears_at_the_next_start() {
    let folder = Rc::new(tempfile::tempdir().unwrap());
    let left = folder.path().join("temporary/4294967295/modules");
    fs::create_dir_all(&left).unwrap();
    let _fixture = Fixture::start(Rc::clone(&folder), &[]);
    assert!(!folder.path().join("temporary").exists());
}
