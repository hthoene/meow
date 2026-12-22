//! Tabs that nobody uses move together, fall asleep and close at last.

use meow_ui_protocol::EntryName;
use serde_json::{Value, json};

use super::fixture::{Fixture, wait};
use crate::{Key, NavigationStep, TabEvent, TabId};

const HOUR: u64 = 60 * 60 * 1000;

impl Fixture {
    /// What a module asks for.
    fn gather(&mut self, tabs: &[u32], name: &str) {
        let tabs = tabs.iter().copied().map(TabId).collect();
        let name = Some(EntryName(name.to_owned())).filter(|name| !name.0.is_empty());
        self.browser.profiles[0].gather(tabs, name);
    }

    fn close_unused(&mut self, tabs: &[u32]) {
        let tabs: Vec<_> = tabs.iter().copied().map(TabId).collect();
        self.browser.profiles[0].close_unused(&tabs, 2);
    }

    fn sleep(&mut self, tabs: &[u32]) {
        for tab in tabs {
            self.browser.profiles[0].sleep(TabId(*tab));
        }
    }

    fn answer(&mut self, tab: u32, is_used: bool) {
        self.tab(tab, TabEvent::UseKnown { is_used });
    }

    fn set_busy(&mut self, busy: bool) {
        self.send(&json!({"type": "setTabBarBusy", "busy": busy}));
    }

    /// Two more tabs of the same website, so that the last one is visible.
    fn with_website() -> Self {
        let mut fixture = Self::with_tabs();
        wait(HOUR);
        fixture.open(1, "https://a.example/2");
        fixture.open(1, "https://d.example/");
        wait(HOUR);
        fixture.take();
        fixture
    }

    fn messages(&self, kind: &str) -> Vec<Value> {
        let mut messages = self.take().1;
        messages.retain(|message| message["type"] == kind);
        messages
    }
}

#[test]
fn unused_tabs_share_an_entry_until_one_of_them_is_shown() {
    let mut fixture = Fixture::with_website();
    fixture.gather(&[2, 5, 6], "a.example");
    let expected = json!({"type": "tabsGathered", "ids": [2, 5], "name": "a.example"});
    assert_eq!(fixture.messages("tabsGathered"), [expected]);
    let bar = ["a>a.example", "b", "c", "a2>a.example", "d*"];
    assert_eq!(fixture.bar(1), bar);

    let topic = json!({"type": "gathered", "name": "a.example"});
    let command = json!({"type": "describeTabMenu", "topic": topic});
    fixture.send(&command);
    let menu = &fixture.messages("tabMenu")[0]["menu"]["content"];
    let ids: Vec<_> = menu["tabs"].as_array().unwrap().iter().collect();
    assert_eq!((&ids[0]["id"], &ids[1]["id"]), (&json!(5), &json!(2)));

    // The keyboard only reaches what the bar shows.
    fixture.press(Key::Tab);
    assert_eq!(fixture.calls().last().unwrap(), "show 3");
    // A single tab needs no entry.
    fixture.send(&json!({"type": "activateTab", "id": 5}));
    assert_eq!(fixture.bar(1), ["a", "b", "c", "a2*", "d"]);
    fixture.send(&command);
    assert!(fixture.messages("tabMenu").is_empty());
}

#[test]
fn the_bar_stays_as_it_is_while_someone_uses_it() {
    let mut fixture = Fixture::with_website();
    fixture.set_busy(true);
    fixture.gather(&[2, 3, 5], "some");
    fixture.close_unused(&[4]);
    wait(HOUR);
    fixture.send(&json!({"type": "activateTab", "id": 3}));
    fixture.send(&json!({"type": "activateTab", "id": 6}));
    fixture.take();
    fixture.set_busy(false);
    // The one that was used meanwhile does not move any more.
    assert_eq!(fixture.calls(), ["ask 4"]);
    assert_eq!(fixture.bar(1), ["a>some", "b", "c", "a2>some", "d*"]);
    // An answer is out of date once the pointer was there again.
    fixture.set_busy(true);
    fixture.answer(4, false);
    assert!(fixture.calls().is_empty());
    fixture.set_busy(false);
    assert_eq!(fixture.calls(), ["ask 4"]);
    fixture.answer(4, false);
    assert_eq!(fixture.calls(), ["close 4 quietly"]);
}

#[test]
fn entries_return_after_a_restart() {
    let mut fixture = Fixture::with_website();
    fixture.gather(&[2, 5], "a.example");
    fixture.close(1, &[2, 3, 4, 5, 6]);
    let mut fixture = fixture.start_again();
    fixture.draw(1);
    let bar = ["(a)>a.example", "(b)", "(c)", "(a2)>a.example", "d*"];
    assert_eq!(fixture.bar(1), bar);
}

#[test]
fn unused_tabs_close_together_and_all_return() {
    let mut fixture = Fixture::with_website();
    fixture.gather(&[2, 5], "a.example");
    fixture.send(&json!({"type": "pinTab", "id": 3, "pinned": true}));
    fixture.take();
    // Neither the pinned nor the visible one is asked about.
    fixture.close_unused(&[2, 3, 4, 5, 6]);
    assert_eq!(fixture.calls(), ["ask 2", "ask 4", "ask 5"]);
    fixture.answer(2, false);
    fixture.answer(4, true);
    assert!(fixture.calls().is_empty());
    fixture.answer(5, false);
    assert_eq!(fixture.calls(), ["close 2 quietly", "close 5 quietly"]);
    fixture.tab(2, TabEvent::Closed);
    assert!(fixture.messages("tabsTidied").is_empty());
    fixture.tab(5, TabEvent::Closed);
    let expected = json!({"type": "tabsTidied", "count": 2, "minutes": 2});
    assert_eq!(fixture.messages("tabsTidied"), [expected]);
    assert_eq!(fixture.bar(1), ["b", "c", "d*"]);

    fixture.send(&json!({"type": "returnTidiedTabs"}));
    let expected = json!({"type": "tabsTidied", "count": 0, "minutes": 0});
    assert_eq!(fixture.messages("tabsTidied"), [expected]);
    let bar = ["b", "(a)>a.example", "c", "(a2)>a.example", "d*"];
    assert_eq!(fixture.bar(1), bar);
    // They sleep, and the engine need not answer for those.
    wait(HOUR);
    fixture.close_unused(&[7, 8]);
    assert!(fixture.calls().is_empty());
    assert_eq!(fixture.bar(1), ["b", "c", "d*"]);
}

#[test]
fn a_tab_that_stays_or_that_the_user_closes_does_not_count() {
    let mut fixture = Fixture::with_website();
    fixture.close_unused(&[2, 4, 5]);
    fixture.answer(2, false);
    fixture.answer(4, false);
    fixture.send(&json!({"type": "closeTab", "id": 5}));
    fixture.take();
    fixture.tab(5, TabEvent::Closed);
    fixture.answer(5, true);
    assert_eq!(fixture.calls(), ["close 2 quietly", "close 4 quietly"]);
    fixture.tab(2, TabEvent::Kept);
    fixture.tab(4, TabEvent::Closed);
    assert_eq!(fixture.messages("tabsTidied")[0]["count"], 1);
}

#[test]
fn unused_tabs_sleep_in_place_until_someone_looks_at_them() {
    let mut fixture = Fixture::with_website();
    fixture.gather(&[2, 5], "a.example");
    fixture.send(&json!({"type": "pinTab", "id": 3, "pinned": true}));
    fixture.take();
    // The visible one is not even asked. A pinned one sleeps if the module says so.
    fixture.sleep(&[2, 3, 4, 5, 6]);
    assert_eq!(fixture.calls(), ["ask 2", "ask 3", "ask 4", "ask 5"]);
    fixture.answer(2, false);
    fixture.answer(3, false);
    fixture.answer(4, true);
    assert!(fixture.calls().is_empty());
    fixture.answer(5, false);
    assert_eq!(fixture.calls(), ["sleep 2", "sleep 3", "sleep 5"]);
    for tab in [2, 3, 5] {
        fixture.tab(tab, TabEvent::FellAsleep);
    }
    let bar = ["(b)", "(a)>a.example", "c", "(a2)>a.example", "d*"];
    assert_eq!(fixture.bar(1), bar);
    fixture.sleep(&[2]);
    assert!(fixture.calls().is_empty());

    // The engine loads the page of a tab that it shows.
    fixture.send(&json!({"type": "activateTab", "id": 3}));
    assert_eq!(fixture.calls(), ["show 3"]);
    fixture.send(&json!({"type": "closeTab", "id": 2}));
    assert_eq!(fixture.calls(), ["close 2"]);
    fixture.tab(2, TabEvent::Closed);
    assert_eq!(fixture.bar(1), ["b*", "c", "(a2)", "d"]);
    let address = "https://a.example/2".to_owned();
    let is_redirect = false;
    let started = NavigationStep::Started {
        address,
        is_redirect,
    };
    fixture.tab(5, TabEvent::Navigation(started));
    assert_eq!(fixture.bar(1), ["b*", "c", "a2", "d"]);
    // The user was faster than the engine.
    fixture.tab(3, TabEvent::FellAsleep);
    assert_eq!(fixture.calls(), ["reload 3"]);
    assert_eq!(fixture.bar(1), ["b*", "c", "a2", "d"]);
}

#[test]
fn a_tab_that_the_user_pins_meanwhile_stays_awake() {
    let mut fixture = Fixture::with_website();
    fixture.sleep(&[2, 3]);
    assert_eq!(fixture.calls(), ["ask 2", "ask 3"]);
    fixture.answer(3, false);
    fixture.send(&json!({"type": "pinTab", "id": 3, "pinned": true}));
    fixture.take();
    fixture.answer(2, false);
    assert_eq!(fixture.calls(), ["sleep 2"]);
}

#[test]
fn a_sleeping_tab_is_shown_instead_of_a_second_one() {
    let mut fixture = Fixture::with_website();
    fixture.open(1, "http://localhost:3000/");
    fixture.open(1, "https://e.example/");
    wait(HOUR);
    fixture.take();
    fixture.tab(2, TabEvent::FellAsleep);
    fixture.tab(7, TabEvent::FellAsleep);
    fixture.relaunch(&["https://a.example"]);
    assert_eq!(fixture.calls(), ["focus window 1", "show 2"]);
    // What sleeps can be out of date.
    fixture.relaunch(&["http://localhost:3000"]);
    assert_eq!(fixture.calls(), ["reload 7", "focus window 1", "show 7"]);
}
