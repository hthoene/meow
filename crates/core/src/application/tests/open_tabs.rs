//! The same address does not open twice by accident.

use serde_json::json;

use super::fixture::{Fixture, wait};
use crate::{
    EventHandler, NavigationStep, NewTab, ProfileId, TabChange, TabEvent, TabId, WindowEvent,
};

impl Fixture {
    fn follow_link(&mut self, from: u32, to: u32, link: Option<&str>) {
        let window = self.browser.window_for_tabs(TabId(from));
        let new = NewTab {
            id: TabId(to),
            window: window.unwrap(),
            foreground: true,
            link: link.map(str::to_owned),
        };
        self.tab(from, TabEvent::Opened(new));
    }

    fn enter(&mut self, tab: u32, input: &str) {
        self.send(&json!({"type": "navigate", "id": tab, "input": input}));
    }

    fn set_tabs(&mut self, settings: &serde_json::Value) {
        self.send(&json!({"type": "setTabSettings", "settings": settings}));
    }
}

#[test]
fn a_link_from_another_program_shows_the_open_tab() {
    let mut fixture = Fixture::with_tabs();
    fixture.relaunch(&["https://a.example"]);
    assert_eq!(fixture.calls(), ["focus window 1", "show 2"]);
    assert_eq!(fixture.bar(1), ["a*", "b", "c"]);
    fixture.relaunch(&["https://a.example/#part"]);
    assert_eq!(fixture.bar(1), ["a>a", "a#part>a*", "b", "c"]);
}

#[test]
fn the_open_tab_may_be_in_another_window() {
    let mut fixture = Fixture::with_two_windows();
    fixture.take();
    fixture.relaunch(&["https://b.example/"]);
    assert_eq!(fixture.calls(), ["focus window 1", "show 4"]);
}

#[test]
fn a_page_of_this_computer_loads_again() {
    let mut fixture = Fixture::with_tabs();
    fixture.open(1, "http://localhost:3000/");
    fixture.take();
    fixture.relaunch(&["http://localhost:3000"]);
    assert_eq!(
        fixture.calls(),
        ["focus window 1", "show 5", "reload 5 unless edited"]
    );
    fixture.set_tabs(&json!({"reloadLocal": false}));
    fixture.relaunch(&["http://localhost:3000"]);
    assert_eq!(fixture.calls(), ["focus window 1", "show 5"]);
}

#[test]
fn an_address_entered_in_a_new_tab_leads_to_the_open_one() {
    let mut fixture = Fixture::with_tabs();
    fixture.send(&json!({"type": "newTab"}));
    fixture.take();
    fixture.enter(5, "a.example");
    assert_eq!(fixture.calls(), ["show 2", "close 5"]);
    // A tab with a page goes where the user wants.
    fixture.enter(2, "b.example");
    assert_eq!(fixture.calls(), ["navigate 2 http://b.example"]);
    fixture.set_tabs(&json!({"avoidDuplicates": false}));
    fixture.enter(5, "a.example");
    assert_eq!(fixture.calls(), ["navigate 5 http://a.example"]);
}

#[test]
fn a_link_that_opens_a_tab_shows_the_open_one() {
    let mut fixture = Fixture::with_tabs();
    fixture.follow_link(4, 9, Some("https://a.example/"));
    assert_eq!(fixture.calls(), ["close 9", "show 2"]);
    fixture.tab(9, TabEvent::Closed);
    // The page needs the connection to what it opened, or the link leads to the page itself.
    fixture.follow_link(2, 10, None);
    fixture.follow_link(2, 11, Some("https://a.example/"));
    assert_eq!(fixture.calls(), ["show 10", "show 11"]);
}

#[test]
fn tabs_the_user_opened_on_purpose_stay_and_the_last_used_one_appears() {
    let mut fixture = Fixture::with_tabs();
    fixture.send(&json!({"type": "duplicateTab", "id": 2}));
    fixture.open(1, "https://a.example/");
    assert_eq!(fixture.bar(1), ["a>a", "a>a", "a>a*", "b", "c"]);
    wait(1000);
    fixture.send(&json!({"type": "activateTab", "id": 5}));
    fixture.send(&json!({"type": "activateTab", "id": 4}));
    fixture.take();
    fixture.relaunch(&["https://a.example/"]);
    assert_eq!(fixture.calls(), ["focus window 1", "show 5"]);
}

#[test]
fn an_address_is_known_by_what_led_to_it_even_after_a_restart() {
    const PAGE: &str = "http://localhost:3000/board";
    let mut fixture = Fixture::with_tabs();
    fixture.open(1, "http://localhost:3000/");
    fixture.tab(5, TabEvent::Changed(TabChange::Address(PAGE.to_owned())));
    fixture.tab(
        5,
        TabEvent::Navigation(NavigationStep::Finished { status: None }),
    );
    fixture.send(&json!({"type": "activateTab", "id": 2}));
    fixture.close(1, &[2, 3, 4, 5]);

    let mut fixture = fixture.restart(&["http://localhost:3000", "http://localhost:3000/"]);
    fixture.ready(ProfileId::FIRST);
    let opened = fixture.calls().into_iter();
    let opened: Vec<_> = opened
        .filter(|call| call.starts_with("open http"))
        .collect();
    assert_eq!(opened, [format!("open {PAGE} in 1")]);
}

#[test]
fn the_window_with_the_wanted_tab_opens_first() {
    let mut fixture = Fixture::with_two_windows();
    fixture.close(1, &[3, 4, 5]);
    fixture.tab(2, TabEvent::Closed);
    fixture.window(2, WindowEvent::Closed);
    let mut fixture = fixture.restart(&["https://b.example/"]);
    fixture.ready(ProfileId::FIRST);
    fixture.draw(1);
    assert_eq!(fixture.bar(1), ["(a)", "b*", "(c)"]);
}
