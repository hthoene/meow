//! The main menu and the size of pages.

use serde_json::{Value, json};

use super::fixture::{Fixture, anchor};
use crate::{TabChange, TabEvent, WindowEvent, Zoom};

fn choose(fixture: &mut Fixture, entry: &str) -> (Vec<String>, Vec<Value>) {
    fixture.take();
    fixture.send(&json!({"type": "chooseMainMenuEntry", "entry": entry}));
    fixture.take()
}

#[test]
fn entries_lead_where_their_shortcuts_lead() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "openMenu", "menu": "main", "anchor": anchor()}));
    fixture.window(1, WindowEvent::PopupChanged { is_open: true });
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["menu Main in 1"]);
    assert_eq!(messages[0]["menu"], json!({"type": "main"}));

    let (calls, _) = choose(&mut fixture, "print");
    assert_eq!(calls, ["close popup in 1", "Print for 1"]);
    let (calls, _) = choose(&mut fixture, "findOnPage");
    assert_eq!(calls, ["open find bar of 1 with \"\""]);
    let (_, messages) = choose(&mut fixture, "downloads");
    assert_eq!(messages[0]["type"], "downloadMenuRequested");
    let (calls, _) = choose(&mut fixture, "newWindow");
    assert_eq!(calls, ["open window in 1", "open about:blank in 2"]);
}

#[test]
fn the_page_with_the_extensions_opens_only_once() {
    let mut fixture = Fixture::new();
    let (calls, _) = choose(&mut fixture, "extensions");
    assert!(calls.contains(&"open chrome://extensions/ in 1".to_owned()));
    fixture.send(&json!({"type": "activateTab", "id": 1}));
    let (calls, _) = choose(&mut fixture, "extensions");
    assert_eq!(calls, ["show 2"]);

    fixture.send(&json!({"type": "activateTab", "id": 1}));
    fixture.take();
    fixture.tab(2, TabEvent::Shown);
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["show 2"]);
    assert_eq!(messages[0]["type"], "tabActivated");
}

#[test]
fn the_interface_shows_the_size_of_a_page_only_when_it_changes() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "zoom", "id": 1, "step": "enlarge"}));
    assert_eq!(fixture.calls(), ["Enlarge 1"]);
    fixture.send(&json!({"type": "openMenu", "menu": "zoom", "anchor": anchor()}));
    fixture.window(1, WindowEvent::PopupChanged { is_open: true });
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["menu Zoom in 1"]);
    assert_eq!(messages[0]["menu"], json!({"type": "zoom"}));

    let zoom = Zoom {
        percent: 110,
        changed: true,
        ..Zoom::default()
    };
    fixture.tab(1, TabEvent::Changed(TabChange::Zoom(zoom)));
    assert_eq!(fixture.take().1[0]["tab"]["zoom"]["percent"], 110);
    fixture.tab(1, TabEvent::Changed(TabChange::Zoom(zoom)));
    assert!(fixture.take().1.is_empty());
}
