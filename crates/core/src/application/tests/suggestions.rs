//! What the address bar suggests, and where it searches.

use meow_module_api::{
    network::{FetchId, FetchResponse, FetchResult},
    tabs::Transition,
};
use serde_json::{Value, json};

use super::{fixture::Fixture, private_windows::with_private_window};
use crate::{NavigationStep, ProfileEvent, TabEvent, engine::TabChange};

fn visit(fixture: &mut Fixture, tab: u32, address: &str, title: &str) {
    let address = address.to_owned();
    let started = NavigationStep::Started {
        address: address.clone(),
        is_redirect: false,
    };
    let committed = NavigationStep::Committed {
        address: address.clone(),
        transition: Transition::Link,
    };
    fixture.tab(tab, TabEvent::Navigation(started));
    fixture.tab(tab, TabEvent::Navigation(committed));
    fixture.tab(tab, TabEvent::Changed(TabChange::Address(address)));
    let title = TabChange::Title(title.to_owned());
    fixture.tab(tab, TabEvent::Changed(title));
}

fn send(fixture: &mut Fixture, window: u32, command: &Value) {
    fixture.send_from(window, &json!({"type": "suggestions", "command": command}));
}

fn find(fixture: &mut Fixture, window: u32, tab: u32, text: &str) {
    find_with(fixture, window, tab, text, false);
}

fn find_with(fixture: &mut Fixture, window: u32, tab: u32, text: &str, completes: bool) {
    let place = json!({"x": 0.0, "y": 0.0, "width": 9.0, "height": 9.0});
    let find = json!({
        "type": "find", "tab": tab, "number": 1, "text": text, "completes": completes, "place": place
    });
    send(fixture, window, &find);
}

/// The last list that arrived.
fn list(fixture: &Fixture) -> Value {
    let (_, messages) = fixture.take();
    let mut messages = messages.into_iter().rev();
    let list = messages.find(|message| message["type"] == "suggestions");
    list.unwrap()["list"].take()
}

fn entries(list: &Value) -> Vec<(&str, &str)> {
    let entries = list["entries"].as_array().unwrap().iter();
    entries
        .map(|entry| {
            (
                entry["kind"].as_str().unwrap(),
                entry["title"].as_str().unwrap(),
            )
        })
        .collect()
}

fn choose(fixture: &mut Fixture, index: Option<u32>) -> Vec<String> {
    fixture.take();
    let choose = json!({"type": "choose", "number": 1, "index": index});
    send(fixture, 1, &choose);
    fixture.calls()
}

fn set_search(fixture: &mut Fixture, window: u32, engine: &str, suggests: bool) {
    let settings = json!({"engine": engine, "ownAddress": null, "suggests": suggests});
    let command = json!({"type": "setSearchSettings", "settings": settings});
    fixture.send_from(window, &command);
}

/// Two pages in the history, and the second one is open in tab 2 behind the visible tab 1.
fn with_pages() -> Fixture {
    let mut fixture = Fixture::new();
    visit(&mut fixture, 1, "https://lamps.example/", "Lamps");
    visit(&mut fixture, 1, "https://a.example/", "A");
    fixture.press("Mod+T");
    visit(&mut fixture, 2, "https://b.example/", "Lampshades");
    fixture.send(&json!({"type": "activateTab", "id": 1}));
    fixture
}

#[test]
fn an_open_tab_is_shown_instead_of_opening_its_page_again() {
    let mut fixture = with_pages();
    find(&mut fixture, 1, 1, "lam");
    fixture.wait_for_history();
    let found = list(&fixture);
    assert_eq!(entries(&found), [("tab", "Lampshades"), ("page", "Lamps")]);
    assert_eq!(found["searchEngine"], "Google");
    let calls = choose(&mut fixture, Some(0));
    assert!(calls.contains(&"show 2".to_owned()), "{calls:?}");
    assert!(!calls.iter().any(|call| call.starts_with("navigate")));
}

#[test]
fn only_a_chosen_suggestion_opens() {
    let mut fixture = with_pages();
    find(&mut fixture, 1, 1, "lam");
    fixture.wait_for_history();
    let calls = choose(&mut fixture, Some(1));
    assert!(calls.contains(&"navigate 1 https://lamps.example/".to_owned()));
    assert!(calls.contains(&"suggestions in 1: Hide".to_owned()));

    find(&mut fixture, 1, 1, "lam");
    fixture.wait_for_history();
    let calls = choose(&mut fixture, None);
    let search = "navigate 1 https://www.google.com/search?q=lam";
    assert!(calls.contains(&search.to_owned()), "{calls:?}");
}

#[test]
fn an_earlier_search_searches_again_until_it_is_removed() {
    let mut fixture = with_pages();
    let results = "https://www.google.com/search?q=lamp+oil";
    fixture.send(&json!({"type": "navigate", "id": 1, "input": "lamp oil"}));
    visit(&mut fixture, 1, results, "lamp oil - Google Search");
    visit(&mut fixture, 1, "https://a.example/", "A");
    let expected = [
        ("tab", "Lampshades"),
        ("earlierSearch", "lamp oil"),
        ("page", "Lamps"),
    ];
    find(&mut fixture, 1, 1, "l");
    fixture.wait_for_history();
    assert_eq!(entries(&list(&fixture)), expected);
    set_search(&mut fixture, 1, "ecosia", false);
    let calls = choose(&mut fixture, Some(1));
    let search = "navigate 1 https://www.ecosia.org/search?q=lamp+oil";
    assert!(calls.contains(&search.to_owned()), "{calls:?}");

    find(&mut fixture, 1, 1, "l");
    fixture.wait_for_history();
    let remove = |index| json!({"type": "remove", "number": 1, "index": index});
    send(&mut fixture, 1, &remove(1));
    fixture.wait_for_history();
    assert!(fixture.calls().contains(&format!("forget {results}")));
    fixture.wait_for_history();
    assert_eq!(entries(&list(&fixture)), [expected[0], expected[2]]);
    send(&mut fixture, 1, &remove(1));
    fixture.wait_for_history();
    fixture.wait_for_history();
    // An open tab cannot be removed.
    send(&mut fixture, 1, &remove(0));
    assert_eq!(entries(&list(&fixture)), [expected[0]]);
}

#[test]
fn an_answer_for_an_older_text_is_not_shown() {
    let mut fixture = with_pages();
    find(&mut fixture, 1, 1, "lam");
    send(&mut fixture, 1, &json!({"type": "hide"}));
    fixture.take();
    fixture.wait_for_history();
    assert!(fixture.told("suggestions").is_empty());
}

#[test]
fn the_search_engine_only_gets_letters_if_the_user_wants_that() {
    let mut fixture = with_pages();
    find(&mut fixture, 1, 1, "lam");
    assert!(!fixture.calls().iter().any(|call| call.starts_with("fetch")));

    set_search(&mut fixture, 1, "duckDuckGo", true);
    find(&mut fixture, 1, 1, "lamps.example");
    assert!(!fixture.calls().iter().any(|call| call.starts_with("fetch")));
    fixture.wait_for_history();
    fixture.wait_for_history();

    find(&mut fixture, 1, 1, "lam");
    let fetch = "fetch https://duckduckgo.com/ac/?type=list&q=lam in 1";
    assert!(fixture.calls().contains(&fetch.to_owned()));
    fixture.wait_for_history();
    let response = FetchResponse::new(200_u16).body(br#"["lam",["lam","lamb stew"]]"#.to_vec());
    let result = FetchResult::new(FetchId::from_raw((1 << 63) + 1), Ok(response));
    let profile = fixture.engine.0.borrow().profiles[0].id;
    fixture.profile(profile, ProfileEvent::FetchFinished(result));
    let found = list(&fixture);
    assert_eq!(entries(&found)[2..], [("search", "lamb stew")]);
    let calls = choose(&mut fixture, Some(2));
    let search = "navigate 1 https://duckduckgo.com/?q=lamb+stew";
    assert!(calls.contains(&search.to_owned()), "{calls:?}");
}

#[test]
fn a_private_window_shows_nothing_of_others_and_asks_no_search_engine() {
    let mut fixture = with_private_window();
    visit(&mut fixture, 2, "https://lamps.example/", "Lamps");
    set_search(&mut fixture, 3, "duckDuckGo", true);
    fixture.take();
    let tab = fixture.engine.0.borrow().last_tab;
    find(&mut fixture, 3, tab, "lam");
    let (calls, messages) = fixture.take();
    assert!(
        !calls.iter().any(|call| call.starts_with("fetch")),
        "{calls:?}"
    );
    let list = messages
        .iter()
        .find(|message| message["type"] == "suggestions");
    let list = &list.unwrap()["list"];
    assert!(entries(list).is_empty());
    assert_eq!(list["searchEngine"], "DuckDuckGo");
}

#[test]
fn the_search_engine_also_applies_to_the_context_menu() {
    let mut fixture = Fixture::new();
    set_search(&mut fixture, 1, "ecosia", false);
    fixture.take();
    let terms = "lamps".to_owned();
    fixture.tab(1, TabEvent::SearchRequested { terms });
    let calls = fixture.calls();
    let open = "open https://www.ecosia.org/search?q=lamps in 1";
    assert!(calls.contains(&open.to_owned()), "{calls:?}");
}

#[test]
fn a_website_whose_address_was_typed_is_completed_and_opens_in_a_used_tab() {
    let mut fixture = Fixture::new();
    visit(&mut fixture, 1, "https://a.example/", "A");
    fixture.press("Mod+T");
    let lamps = "https://lamps.example/";
    fixture.send(&json!({"type": "navigate", "id": 2, "input": "lamps.example"}));
    visit(&mut fixture, 2, lamps, "Lamps");
    fixture.send(&json!({"type": "activateTab", "id": 1}));
    find_with(&mut fixture, 1, 1, "l", true);
    fixture.wait_for_history();
    let found = list(&fixture);
    assert_eq!(found["completed"], "lamps.example");
    assert_eq!(found["selected"], 0);
    assert_eq!(entries(&found), [("page", "Lamps"), ("tab", "Lamps")]);
    let calls = choose(&mut fixture, Some(0));
    assert!(calls.contains(&format!("navigate 1 {lamps}")), "{calls:?}");

    find(&mut fixture, 1, 1, "l");
    fixture.wait_for_history();
    let found = list(&fixture);
    assert_eq!(found["completed"], Value::Null);
    assert_eq!(found["selected"], Value::Null);
    assert_eq!(entries(&found), [("tab", "Lamps")]);

    let open = json!({"type": "openCompleted", "tab": 1, "url": lamps});
    send(&mut fixture, 1, &open);
    assert!(fixture.calls().contains(&format!("navigate 1 {lamps}")));

    let settings =
        json!({"engine": "google", "ownAddress": null, "suggests": false, "completes": false});
    fixture.send(&json!({"type": "setSearchSettings", "settings": settings}));
    find_with(&mut fixture, 1, 1, "l", true);
    fixture.wait_for_history();
    assert_eq!(list(&fixture)["completed"], Value::Null);
}

#[test]
fn a_completed_website_that_is_open_is_shown_like_a_typed_one() {
    let mut fixture = Fixture::new();
    let open = |tab: u32, url: &str| json!({"type": "openCompleted", "tab": tab, "url": url});
    let lamps = "https://www.lamps.example/";
    visit(&mut fixture, 1, lamps, "Lamps");
    fixture.press("Mod+T");
    fixture.take();
    send(&mut fixture, 1, &open(2, lamps));
    let calls = fixture.calls();
    assert!(
        calls.ends_with(&["show 1".to_owned(), "close 2".to_owned()]),
        "{calls:?}"
    );
    fixture.tab(2, TabEvent::Closed);

    // The website sent the tab from the typed name to a page of its own.
    fixture.send(&json!({"type": "navigate", "id": 1, "input": "oil.example"}));
    let started = NavigationStep::Started {
        address: "https://oil.example/".to_owned(),
        is_redirect: false,
    };
    let english = "https://www.oil.example/en/".to_owned();
    let committed = NavigationStep::Committed {
        address: english.clone(),
        transition: Transition::Other,
    };
    fixture.tab(
        1,
        TabEvent::Navigation(NavigationStep::Finished { status: None }),
    );
    fixture.tab(1, TabEvent::Navigation(started));
    fixture.tab(1, TabEvent::Navigation(committed));
    fixture.tab(1, TabEvent::Changed(TabChange::Address(english)));
    fixture.press("Mod+T");
    fixture.take();
    send(&mut fixture, 1, &open(3, "https://www.oil.example/"));
    let calls = fixture.calls();
    assert!(
        calls.ends_with(&["show 1".to_owned(), "close 3".to_owned()]),
        "{calls:?}"
    );
    fixture.tab(3, TabEvent::Closed);

    // A tab with a page goes where the user wants.
    fixture.open(1, "https://b.example/");
    fixture.take();
    send(&mut fixture, 1, &open(4, "https://www.oil.example/"));
    let expected = "navigate 4 https://www.oil.example/".to_owned();
    assert!(fixture.calls().contains(&expected));
}
