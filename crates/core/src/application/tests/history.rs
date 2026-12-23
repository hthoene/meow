use meow_module_api::tabs::Transition;
use serde_json::{Value, json};

use super::fixture::{Fixture, wait};
use crate::{Key, NavigationStep, ProfileEvent, TabEvent, engine::TabChange};

const PAGE: &str = "https://a.example/";

fn visit(fixture: &mut Fixture, tab: u32, address: &str, title: &str) {
    let started = NavigationStep::Started {
        address: address.to_owned(),
        is_redirect: false,
    };
    let committed = NavigationStep::Committed {
        address: address.to_owned(),
        transition: Transition::Link,
    };
    fixture.tab(tab, TabEvent::Navigation(started));
    fixture.tab(tab, TabEvent::Navigation(committed));
    change(fixture, tab, TabChange::Address(address.to_owned()));
    change(fixture, tab, TabChange::Title(title.to_owned()));
}

fn change(fixture: &mut Fixture, tab: u32, change: TabChange) {
    fixture.tab(tab, TabEvent::Changed(change));
}

fn send(fixture: &mut Fixture, window: u32, command: &Value) {
    fixture.send_from(window, &json!({"type": "history", "command": command}));
}

/// The history as its page gets it.
fn list(fixture: &mut Fixture, text: &str) -> Value {
    fixture.take();
    let search = json!({"type": "find", "number": 1, "text": text, "before": null, "limit": 50});
    send(fixture, 1, &search);
    fixture.wait_for_history();
    let (_, messages) = fixture.take();
    let mut found = messages
        .into_iter()
        .filter(|it| it["type"] == "historyFound");
    found.next().unwrap()["list"].take()
}

fn titles(list: &Value) -> Vec<&str> {
    let visits = list["visits"].as_array().unwrap().iter();
    visits
        .map(|visit| visit["title"].as_str().unwrap())
        .collect()
}

fn failed_page(fixture: &mut Fixture, address: &str) {
    let address = address.to_owned();
    let started = NavigationStep::Started {
        address: address.clone(),
        is_redirect: false,
    };
    fixture.tab(1, TabEvent::Navigation(started));
    change(fixture, 1, TabChange::Address(address.clone()));
    let error = "ERR_FAILED".to_owned();
    let failed = NavigationStep::Failed { address, error };
    fixture.tab(1, TabEvent::Navigation(failed));
}

#[test]
fn only_websites_that_opened_are_visits() {
    let mut fixture = Fixture::new();
    visit(&mut fixture, 1, PAGE, "First");
    // Reloading is no visit.
    visit(&mut fixture, 1, PAGE, "First");
    wait(1);
    change(&mut fixture, 1, TabChange::Address(format!("{PAGE}#part")));
    failed_page(&mut fixture, "https://missing.example/");
    visit(&mut fixture, 1, "meow://settings/", "Settings");
    assert_eq!(titles(&list(&mut fixture, "")), ["First", "First"]);

    wait(60_000);
    visit(&mut fixture, 1, "https://b.example/", "Second");
    wait(60_000);
    change(&mut fixture, 1, TabChange::Title("(1) Message".to_owned()));
    assert_eq!(titles(&list(&mut fixture, "b.ex")), ["Second"]);
}

#[test]
fn a_restored_tab_is_no_visit() {
    let mut fixture = Fixture::new();
    visit(&mut fixture, 1, PAGE, "First");
    let folder = fixture.folder.clone();
    drop(fixture);
    let mut fixture = Fixture::start(folder, &[]);
    let profile = fixture.engine.0.borrow().profiles[0].id;
    fixture.ready(profile);
    fixture.draw(1);
    visit(&mut fixture, 1, PAGE, "First");
    assert_eq!(titles(&list(&mut fixture, "")), ["First"]);
}

#[test]
fn the_shortcut_shows_the_page_once() {
    let mut fixture = Fixture::new();
    fixture.press(Key::Character(if cfg!(target_os = "macos") {
        'Y'
    } else {
        'H'
    }));
    assert_eq!(fixture.calls(), ["open meow://history/ in 1", "show 2"]);
    fixture.press(Key::Character(if cfg!(target_os = "macos") {
        'Y'
    } else {
        'H'
    }));
    assert!(fixture.calls().iter().all(|call| !call.starts_with("open")));
}

#[test]
fn a_removed_page_is_also_gone_from_the_closed_tabs() {
    let mut fixture = Fixture::new();
    visit(&mut fixture, 1, PAGE, "First");
    fixture.press(Key::Character('T'));
    visit(&mut fixture, 2, PAGE, "First");
    fixture.send(&json!({"type": "closeTab", "id": 2}));
    fixture.tab(2, TabEvent::Closed);
    // Pages of Meow are not listed.
    fixture.press(Key::Character('T'));
    visit(&mut fixture, 3, "meow://settings/", "Settings");
    fixture.send(&json!({"type": "closeTab", "id": 3}));
    fixture.tab(3, TabEvent::Closed);
    assert_eq!(
        list(&mut fixture, "")["closed"].as_array().unwrap().len(),
        1
    );

    let remove =
        json!({"type": "remove", "url": PAGE, "since": 0, "until": 1_000_000_000_000_000_u64});
    send(&mut fixture, 1, &remove);
    assert!(fixture.calls().contains(&format!("forget {PAGE}")));
    let list = list(&mut fixture, "");
    assert!(titles(&list).is_empty());
    assert!(list["closed"].as_array().unwrap().is_empty());
}

#[test]
fn data_is_reported_as_cleared_once_chromium_and_the_history_are_done() {
    let mut fixture = Fixture::new();
    visit(&mut fixture, 1, PAGE, "First");
    let data = json!({"history": true, "cookies": false, "cache": false, "downloads": false});
    let clear = json!({"type": "clear", "span": "all", "data": data});
    fixture.send(&json!({"type": "browsingData", "command": clear}));
    let profile = fixture.engine.0.borrow().profiles[0].id;
    fixture.wait_for_history();
    assert!(fixture.told("browsingDataCleared").is_empty());
    fixture.profile(profile, ProfileEvent::DataCleared { is_complete: true });
    assert_eq!(fixture.told("browsingDataCleared"), [1]);
    assert!(titles(&list(&mut fixture, "")).is_empty());
}
