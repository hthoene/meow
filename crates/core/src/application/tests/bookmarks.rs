use serde_json::{Value, json};

use super::{
    fixture::{Fixture, anchor},
    profiles::two_open_profiles,
};
use crate::{Key, TabEvent, engine::TabChange};

const PAGE: &str = "https://a.example/";

fn visit(fixture: &mut Fixture, tab: u32, address: &str) {
    let change = TabChange::Address(address.to_owned());
    fixture.tab(tab, TabEvent::Changed(change));
}

fn send(fixture: &mut Fixture, window: u32, command: &Value) {
    fixture.send_from(window, &json!({"type": "bookmarks", "command": command}));
}

fn open_menu(fixture: &mut Fixture, topic: &Value) {
    let command = json!({"type": "openMenu", "topic": topic, "anchor": anchor()});
    send(fixture, 1, &command);
    fixture.window(1, crate::WindowEvent::PopupChanged { is_open: true });
}

/// The last message of this type.
fn last(fixture: &Fixture, kind: &str) -> Value {
    let (_, messages) = fixture.take();
    let mut messages = messages.into_iter().rev();
    messages.find(|message| message["type"] == kind).unwrap()
}

/// The menu as its page gets it.
fn menu(fixture: &mut Fixture) -> Value {
    fixture.take();
    send(fixture, 1, &json!({"type": "describeMenu"}));
    last(fixture, "bookmarkMenu")["menu"].take()
}

#[test]
fn the_shortcut_saves_the_page_once_and_leads_to_its_form() {
    let mut fixture = Fixture::new();
    visit(&mut fixture, 1, PAGE);
    for _ in 0..2 {
        fixture.press(Key::Character('D'));
        let requested = last(&fixture, "bookmarkMenuRequested");
        open_menu(&mut fixture, &requested["topic"]);
        let menu = menu(&mut fixture);
        assert_eq!(menu["topic"], json!({"type": "edit", "id": 1}));
        assert_eq!(menu["saved"], 1);
        assert_eq!(menu["list"]["entries"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn an_empty_tab_cannot_be_saved() {
    let mut fixture = Fixture::new();
    open_menu(&mut fixture, &json!({"type": "visiblePage"}));
    let menu = menu(&mut fixture);
    assert_eq!(menu["topic"], json!({"type": "all"}));
    assert_eq!(menu["canSave"], false);
}

#[test]
fn the_star_follows_the_visible_page() {
    let mut fixture = Fixture::new();
    visit(&mut fixture, 1, PAGE);
    open_menu(&mut fixture, &json!({"type": "all"}));
    send(&mut fixture, 1, &json!({"type": "saveVisiblePage"}));
    assert_eq!(last(&fixture, "pageSavedChanged")["saved"], true);
    visit(&mut fixture, 1, "https://b.example/");
    assert_eq!(last(&fixture, "pageSavedChanged")["saved"], false);
    visit(&mut fixture, 1, PAGE);
    assert_eq!(last(&fixture, "pageSavedChanged")["saved"], true);
    send(&mut fixture, 1, &json!({"type": "remove", "id": 1}));
    assert_eq!(last(&fixture, "pageSavedChanged")["saved"], false);
}

#[test]
fn all_windows_of_the_profile_show_a_change_in_their_bar() {
    let mut fixture = two_open_profiles();
    fixture.press(Key::Character('N'));
    let window = 3;
    fixture.draw(window);
    visit(&mut fixture, 3, PAGE);
    fixture.take();
    send(&mut fixture, window, &json!({"type": "saveVisiblePage"}));
    assert!(fixture.told("bookmarkBarChanged").is_empty());

    let layout = json!({"bookmarkBar": true});
    let appearance = json!({"type": "setAppearance", "appearance": {"layout": layout}});
    fixture.send(&appearance);
    assert_eq!(fixture.told("bookmarkBarChanged"), [1, window]);
    send(&mut fixture, window, &json!({"type": "remove", "id": 1}));
    assert_eq!(fixture.told("bookmarkBarChanged"), [1, window]);
}

#[test]
fn a_bookmark_opens_in_the_visible_tab_or_behind_it() {
    let mut fixture = Fixture::new();
    visit(&mut fixture, 1, PAGE);
    open_menu(&mut fixture, &json!({"type": "visiblePage"}));
    visit(&mut fixture, 1, "https://b.example/");
    fixture.take();
    let mut open = |new_tab| {
        let command = json!({"type": "open", "id": 1, "newTab": new_tab});
        send(&mut fixture, 1, &command);
        fixture.calls()
    };
    assert_eq!(open(true), [format!("open {PAGE} in 1")]);
    let expected = ["close popup in 1".to_owned(), format!("navigate 1 {PAGE}")];
    assert_eq!(open(false), expected);
}

#[test]
fn the_interface_knows_whose_menu_is_open() {
    let mut fixture = Fixture::new();
    let all = json!({"type": "all"});
    open_menu(&mut fixture, &all);
    assert_eq!(last(&fixture, "menuShown")["menu"]["topic"], all);
    send(&mut fixture, 1, &json!({"type": "closeMenu"}));
    fixture.window(1, crate::WindowEvent::PopupChanged { is_open: false });
    assert_eq!(last(&fixture, "menuShown")["menu"], Value::Null);
}

#[test]
fn a_menu_closes_once_its_folder_is_gone() {
    let mut fixture = Fixture::new();
    visit(&mut fixture, 1, PAGE);
    open_menu(&mut fixture, &json!({"type": "visiblePage"}));
    let command = json!({"type": "moveToNewFolder", "id": 1, "name": "Travel"});
    send(&mut fixture, 1, &command);
    open_menu(&mut fixture, &json!({"type": "folder", "id": 2}));
    fixture.take();
    send(&mut fixture, 1, &json!({"type": "remove", "id": 2}));
    assert_eq!(fixture.calls(), ["close popup in 1"]);
}

#[test]
fn bookmarks_return_after_a_restart_but_not_those_of_private_windows() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "openPrivateWindow"}));
    let private = fixture.engine.0.borrow().profiles[1].id;
    fixture.ready(private);
    fixture.draw(2);
    for (window, tab, address) in [(1, 1, PAGE), (2, 2, "https://secret.example/")] {
        visit(&mut fixture, tab, address);
        send(&mut fixture, window, &json!({"type": "saveVisiblePage"}));
    }
    let folder = fixture.folder.clone();
    drop(fixture);

    let mut fixture = Fixture::start(folder, &[]);
    let profile = fixture.engine.0.borrow().profiles[0].id;
    fixture.ready(profile);
    fixture.draw(1);
    open_menu(&mut fixture, &json!({"type": "all"}));
    let menu = menu(&mut fixture);
    let entries = menu["list"]["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["content"]["url"], PAGE);
}
