//! Tabs of the same website form a group.

use serde_json::json;

use super::fixture::{Fixture, wait};
use crate::{NewTab, TabChange, TabEvent, TabId, WindowId};

impl Fixture {
    fn go(&mut self, tab: u32, address: &str) {
        let address = address.to_owned();
        self.tab(tab, TabEvent::Changed(TabChange::Address(address)));
    }

    fn set_groups(&mut self, groups: bool) {
        let settings = json!({"groupWebsites": groups});
        self.send(&json!({"type": "setTabSettings", "settings": settings}));
    }
}

#[test]
fn the_second_tab_of_a_website_forms_a_group_that_ends_with_it() {
    let mut fixture = Fixture::with_tabs();
    fixture.open(1, "https://www.a.example/2");
    let arranged = &fixture.messages("tabsArranged")[0]["tabs"];
    assert_eq!(arranged[1], json!({"id": 5, "group": "a.example"}));
    assert_eq!(arranged[2], json!({"id": 3, "group": null}));
    assert_eq!(fixture.bar(1), ["a>a", "www.a2>a*", "b", "c"]);
    fixture.send(&json!({"type": "closeTab", "id": 2}));
    fixture.tab(2, TabEvent::Closed);
    assert_eq!(fixture.bar(1), ["www.a2*", "b", "c"]);
}

#[test]
fn a_tab_follows_the_website_it_shows() {
    let mut fixture = Fixture::with_website();
    assert_eq!(fixture.bar(1), ["a>a", "a2>a", "d*", "b", "c"]);
    fixture.go(6, "https://b.example/");
    assert_eq!(fixture.bar(1), ["a>a", "a2>a", "b>b*", "b>b", "c"]);
    fixture.go(2, "https://c.example/");
    assert_eq!(fixture.bar(1), ["a2", "b>b*", "b>b", "c>c", "c>c"]);
    // Within a website, nothing moves.
    fixture.take();
    fixture.go(6, "https://b.example/2");
    assert!(fixture.messages("tabsArranged").is_empty());
}

#[test]
fn a_tab_stays_beside_its_opener_until_it_has_an_address() {
    let mut fixture = Fixture::with_website();
    let new = NewTab {
        id: TabId(20),
        window: WindowId(1),
        foreground: false,
        link: None,
    };
    fixture.tab(2, TabEvent::Opened(new));
    fixture.go(20, "about:blank");
    assert_eq!(fixture.bar(1), ["a>a", ">a", "a2>a", "d*", "b", "c"]);
    fixture.go(20, "https://e.example/");
    assert_eq!(fixture.bar(1), ["a>a", "a2>a", "e", "d*", "b", "c"]);
}

#[test]
fn nothing_moves_while_someone_uses_the_bar() {
    let mut fixture = Fixture::with_website();
    fixture.set_busy(true);
    fixture.open(1, "https://b.example/2");
    fixture.send(&json!({"type": "closeTab", "id": 2}));
    fixture.tab(2, TabEvent::Closed);
    assert_eq!(fixture.bar(1), ["a2>a", "d", "b2*", "b", "c"]);
    fixture.set_busy(false);
    assert_eq!(fixture.bar(1), ["a2", "d", "b2>b*", "b>b", "c"]);
}

#[test]
fn a_group_shows_its_last_used_tab_and_moves_as_a_whole() {
    let mut fixture = Fixture::with_website();
    wait(1);
    fixture.send(&json!({"type": "activateTab", "id": 2}));
    fixture.send(&json!({"type": "activateTab", "id": 6}));
    fixture.take();
    fixture.send(&json!({"type": "activateGroup", "name": "a.example"}));
    assert_eq!(fixture.calls(), ["show 2"]);
    fixture.send(&json!({"type": "moveGroup", "name": "a.example", "before": 4}));
    assert_eq!(fixture.bar(1), ["d", "b", "a>a*", "a2>a", "c"]);
}

#[test]
fn groups_return_with_reopened_tabs_and_after_a_restart() {
    let mut fixture = Fixture::with_website();
    fixture.send(&json!({"type": "closeTab", "id": 5}));
    fixture.tab(5, TabEvent::Closed);
    fixture.send(&json!({"type": "reopenTab"}));
    assert_eq!(fixture.bar(1), ["a>a", "a2>a*", "d", "b", "c"]);
    fixture.close(1, &[2, 3, 4, 6, 7]);
    let mut fixture = fixture.start_again();
    fixture.draw(1);
    let bar = ["(a)>a", "a2>a*", "(d)", "(b)", "(c)"];
    assert_eq!(fixture.bar(1), bar);
}

#[test]
fn the_setting_ends_and_forms_groups_at_once() {
    let mut fixture = Fixture::with_website();
    fixture.set_groups(false);
    assert_eq!(fixture.bar(1), ["a", "a2", "d*", "b", "c"]);
    fixture.open(1, "https://b.example/2");
    assert_eq!(fixture.bar(1), ["a", "a2", "d", "b2*", "b", "c"]);
    fixture.set_groups(true);
    assert_eq!(fixture.bar(1), ["a>a", "a2>a", "d", "b2>b*", "b>b", "c"]);
}
