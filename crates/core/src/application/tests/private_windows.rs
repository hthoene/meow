//! Private windows.

use std::{fs, rc::Rc};

use serde_json::{Value, json};

use super::{
    fixture::Fixture,
    profiles::{SECOND, TEMPORARY, two_open_profiles},
};
use crate::{
    ClickTarget, EventHandler, Key, KeyPress, PagePlace, ProfileEvent, ProfileId, TabId,
    WindowEvent,
};

/// Window 3 is private and was opened from the second profile.
pub(super) fn with_private_window() -> Fixture {
    let mut fixture = two_open_profiles();
    let appearance = json!({"mode": "pitchBlack", "language": "de"});
    fixture.send_from(
        2,
        &json!({"type": "setAppearance", "appearance": appearance}),
    );
    fixture.focus(2);
    fixture.send_from(2, &json!({"type": "openPrivateWindow"}));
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
fn a_private_window_has_the_appearance_but_no_profile() {
    let mut fixture = with_private_window();
    let state = state_of(&mut fixture, 3);
    assert_eq!(state["appearance"]["mode"], "pitchBlack");
    assert_eq!(state["appearance"]["language"], "de");
    assert_eq!(state["profiles"]["current"], Value::Null);
    assert_eq!(state["profiles"]["all"], json!([]));

    fixture.send_from(2, &json!({"type": "openPrivateWindow"}));
    assert_eq!(fixture.calls(), ["close popup in 2", "focus window 3"]);
}

#[test]
fn a_private_window_changes_nothing_for_others() {
    let mut fixture = with_private_window();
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
        json!({"type": "chooseMainMenuEntry", "entry": "history"}),
        json!({"type": "chooseMainMenuEntry", "entry": "bookmarks"}),
        json!({"type": "bookmarks", "command": {"type": "saveVisiblePage"}}),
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

    // The next one starts from the beginning.
    fixture.window(3, WindowEvent::Closed);
    fixture.send_from(2, &json!({"type": "openPrivateWindow"}));
    fixture.ready(ProfileId(TEMPORARY.0 - 1));
    let state = state_of(&mut fixture, 4);
    assert_eq!(state["privacy"]["blockThirdPartyCookies"], true);
    assert_eq!(state["appearance"]["mode"], "pitchBlack");
}

#[test]
fn private_windows_have_no_bookmarks() {
    let mut fixture = two_open_profiles();
    let appearance = json!({"layout": {"bookmarkBar": true}});
    fixture.send(&json!({"type": "setAppearance", "appearance": appearance}));
    fixture.send(&json!({"type": "openPrivateWindow"}));
    fixture.ready(TEMPORARY);
    fixture.draw(3);
    let state = state_of(&mut fixture, 3);
    assert_eq!(state["appearance"]["layout"]["bookmarkBar"], false);
    for (key, shift) in [('D', false), ('B', true)] {
        let key = KeyPress {
            key: Key::Character(key),
            shift,
            ..NEW_PRIVATE_WINDOW
        };
        fixture.window(3, WindowEvent::Shortcut(key));
        let (calls, messages) = fixture.take();
        assert!(calls.is_empty() && messages.is_empty(), "{key:?}");
    }
}

#[test]
fn a_private_start_looks_like_the_last_profile() {
    let mut fixture = with_private_window();
    fixture.focus(2);
    let folder = Rc::clone(&fixture.folder);
    drop(fixture);
    let mut fixture = Fixture::start(Rc::clone(&folder), &["--profile=temporary"]);
    fixture.ready(TEMPORARY);
    let state = state_of(&mut fixture, 1);
    assert_eq!(state["appearance"]["mode"], "pitchBlack");
    drop(fixture);
    // It is never the last profile.
    let fixture = Fixture::start(folder, &[]);
    assert_eq!(fixture.engine.0.borrow().profiles[0].id, SECOND);
}

#[test]
fn what_private_windows_left_in_a_crash_disappears_at_the_next_start() {
    let folder = Rc::new(tempfile::tempdir().unwrap());
    let left = folder.path().join("temporary/4294967295/modules");
    fs::create_dir_all(&left).unwrap();
    let _fixture = Fixture::start(Rc::clone(&folder), &[]);
    assert!(!folder.path().join("temporary").exists());
}

const NEW_PRIVATE_WINDOW: KeyPress = KeyPress {
    key: Key::Character('N'),
    command: true,
    control: false,
    shift: true,
    alt: false,
    alt_graph: false,
};

#[test]
fn what_shall_stay_private_opens_in_a_private_window() {
    let link = |name: &str| (format!("https://{name}.example/"), PagePlace::PrivateWindow);
    let mut fixture = Fixture::new();
    assert_eq!(
        fixture.browser.private_link_title(TabId(1)),
        Some("Open link in private window")
    );
    let (address, place) = link("a");
    fixture.window(1, WindowEvent::PageRequested { address, place });
    assert_eq!(fixture.engine.0.borrow().profiles[1].id, TEMPORARY);
    assert!(fixture.calls().is_empty());
    fixture.ready(TEMPORARY);
    assert!(
        fixture
            .calls()
            .contains(&"open https://a.example/ in 2".to_owned())
    );
    fixture.draw(2);
    fixture.take();

    // An extension can ask for it as well.
    let (address, place) = link("b");
    let request = ProfileEvent::PageRequested { address, place };
    fixture.profile(ProfileId::FIRST, request);
    let calls = fixture.calls();
    assert_eq!(
        calls[..2],
        ["focus window 2", "open https://b.example/ in 2"]
    );

    fixture.window(1, WindowEvent::Shortcut(NEW_PRIVATE_WINDOW));
    let window = format!("open window in {}", TEMPORARY.0);
    assert_eq!(fixture.calls(), [&*window, "open meow://private/ in 3"]);
    // A private window needs no other place for it.
    assert_eq!(fixture.browser.private_link_title(TabId(2)), None);
    assert!(
        fixture
            .browser
            .page_menu(TabId(2), &ClickTarget::default())
            .is_empty()
    );
}

#[test]
fn a_page_can_open_in_a_new_window() {
    let mut fixture = Fixture::new();
    let request = WindowEvent::PageRequested {
        address: "https://a.example/".to_owned(),
        place: PagePlace::Window,
    };
    fixture.window(1, request);
    assert_eq!(
        fixture.calls(),
        ["open window in 1", "open https://a.example/ in 2"]
    );
}
