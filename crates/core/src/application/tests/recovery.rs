//! What the user learns if the files of a profile are not where they belong.

use std::{fs, thread, time::Duration};

use serde_json::{Value, json};

use super::{
    fixture::{Fixture, PASSWORD},
    profiles::{SECOND, TEMPORARY},
};
use crate::{ProfileEvent, ProfileId, WindowEvent};

/// What the small window or a page about profiles was told last.
fn last(fixture: &Fixture, kind: &str) -> Value {
    let mut messages = fixture.take().1.into_iter().rev();
    messages.find(|message| message["type"] == kind).unwrap()
}

#[test]
fn a_readable_copy_is_told_until_it_is_gone() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "protectProfile", "id": 1, "password": PASSWORD}));
    fixture.ready(TEMPORARY);
    fixture.window(1, WindowEvent::Closed);
    let protected = fixture.folder.path().join("protected");
    let copy = protected.join("profile-1.readable");
    let released = ProfileEvent::Released { is_in_use: false };
    fixture.profile(ProfileId::FIRST, released);
    // As if it had stayed, which only happens while another program uses it.
    while !protected.join("profile-1").exists() || copy.exists() {
        thread::sleep(Duration::from_millis(1));
    }
    fs::create_dir(&copy).unwrap();
    fixture.browser.wait_for_background();
    let choice = last(&fixture, "profileChoice")["choice"].clone();
    assert_eq!(choice["step"], json!({"type": "exposed", "profile": 1}));
    assert_eq!(choice["exposed"], json!([1]));
    fixture.ready(ProfileId::FIRST);
    fixture.send_from(3, &json!({"type": "ready"}));
    let profiles = |fixture: &Fixture| last(fixture, "snapshot")["state"]["profiles"].clone();
    assert_eq!(profiles(&fixture)["exposed"], json!([1]));

    // The next start removes it.
    let mut fixture = fixture.restart(&[]);
    assert!(!copy.exists());
    fixture.ready(TEMPORARY);
    fixture.send(&json!({"type": "ready"}));
    let choice = last(&fixture, "profileChoice")["choice"].clone();
    assert_eq!(choice["step"]["type"], "password");
    assert_eq!(choice["exposed"], json!([]));
}

#[test]
fn a_profile_out_of_place_does_not_open_empty() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "createProfile", "look": {"name": "Work"}, "password": null}));
    fixture.ready(SECOND);
    fixture.draw(2);
    let profiles = fixture.folders().profiles();
    let protected = fixture.folders().protected_profiles();
    let folder = fixture.folder.clone();
    drop(fixture);
    // A crash came while the profile was away, and now nothing can be put into its place.
    fs::write(profiles.join("profile-2/mine"), "kept").unwrap();
    fs::create_dir(&protected).unwrap();
    fs::rename(
        profiles.join("profile-2"),
        protected.join("profile-2.readable"),
    )
    .unwrap();
    let away = folder.path().join("away");
    fs::rename(&profiles, &away).unwrap();
    fs::write(&profiles, "").unwrap();

    let mut fixture = Fixture::start(folder, &["--profile=2", "https://a.example/"]);
    fixture.ready(TEMPORARY);
    fixture.send(&json!({"type": "ready"}));
    let step = |fixture: &Fixture| last(fixture, "profileChoice")["choice"]["step"].clone();
    let displaced = |is_checking: bool, has_tried: bool| {
        json!({"type": "displaced", "profile": 2, "isChecking": is_checking,
            "hasTried": has_tried})
    };
    assert_eq!(step(&fixture), displaced(false, false));
    let retry = json!({"type": "recoverProfile", "id": 2});
    fixture.send(&retry);
    assert_eq!(step(&fixture), displaced(true, false));
    fixture.browser.wait_for_background();
    assert_eq!(step(&fixture), displaced(false, true));
    fixture.send(&json!({"type": "leaveQuestion"}));
    assert_eq!(step(&fixture)["type"], "choose");
    fixture.send(&json!({"type": "switchProfile", "id": 2}));
    assert_eq!(step(&fixture), displaced(false, false));
    assert_eq!(fixture.engine.0.borrow().profiles.len(), 1);

    fs::remove_file(&profiles).unwrap();
    fs::rename(&away, &profiles).unwrap();
    fixture.send(&retry);
    fixture.browser.wait_for_background();
    fixture.ready(SECOND);
    let calls = fixture.calls();
    assert!(calls.contains(&"close window 1".to_owned()));
    assert!(calls.contains(&"open https://a.example/ in 2".to_owned()));
    let mine = fs::read(profiles.join("profile-2/mine")).unwrap();
    assert_eq!(mine, b"kept");
}
