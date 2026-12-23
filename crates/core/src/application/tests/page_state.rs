//! What the interface shows about the page of a tab, and what the user can do about it.

use serde_json::json;

use super::fixture::Fixture;
use crate::{TabChange, TabEvent};

fn change(fixture: &mut Fixture, change: TabChange) -> serde_json::Value {
    fixture.take();
    fixture.tab(1, TabEvent::Changed(change));
    fixture.take().1[0]["tab"].clone()
}

#[test]
fn a_tab_shows_what_its_page_plays_and_records_until_it_sleeps() {
    let mut fixture = Fixture::new();
    change(&mut fixture, TabChange::Audible(true));
    change(&mut fixture, TabChange::Muted(true));
    let recording = TabChange::Recording {
        camera: true,
        microphone: false,
    };
    let tab = change(&mut fixture, recording);
    let media = json!({"audible": true, "muted": true, "camera": true, "microphone": false});
    assert_eq!(tab["media"], media);

    fixture.send(&json!({"type": "newTab"}));
    fixture.take();
    fixture.tab(1, TabEvent::FellAsleep);
    let media = json!({"audible": false, "muted": true, "camera": false, "microphone": false});
    assert_eq!(fixture.take().1[0]["tab"]["media"], media);
}

#[test]
fn the_user_can_mute_a_page_and_end_one_that_hangs() {
    let mut fixture = Fixture::new();
    let mut control = |action| {
        fixture.send(&json!({"type": "controlPage", "id": 1, "action": action}));
        fixture.calls()
    };
    let calls = control(json!({"type": "mute", "muted": true}));
    assert_eq!(calls, ["Mute { muted: true } 1"]);
    assert_eq!(control(json!({"type": "end"})), ["End 1"]);

    let tab = change(&mut fixture, TabChange::Responding(false));
    assert_eq!(tab["unresponsive"], true);
    let tab = change(&mut fixture, TabChange::Responding(true));
    assert_eq!(tab["unresponsive"], false);
}
