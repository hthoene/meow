//! The menus of the buttons for back and forward.

use serde_json::{Value, json};

use super::fixture::{Fixture, anchor};
use crate::{TabPage, TabPages};

/// Five pages, of which the fourth is visible.
fn with_pages() -> Fixture {
    let fixture = Fixture::new();
    let pages = [
        "about:blank",
        "https://a.example/",
        "https://b.example/",
        "https://c.example/",
    ];
    let pages = pages.into_iter().chain(["https://d.example/"]);
    let pages = pages.map(|address| TabPage {
        address: address.to_owned(),
        title: format!("Title of {address}"),
    });
    fixture.engine.0.borrow_mut().pages = TabPages {
        all: pages.collect(),
        current: 3,
    };
    fixture
}

fn positions(fixture: &mut Fixture, menu: &str) -> Vec<u64> {
    fixture.send(&json!({"type": "openMenu", "menu": menu, "anchor": anchor()}));
    fixture.take();
    fixture.send(&json!({"type": "describeSteps"}));
    let (_, messages) = fixture.take();
    let pages = messages[0]["steps"]["pages"].as_array().unwrap();
    let positions = pages.iter().map(|page| page["position"].as_u64());
    positions.map(Option::unwrap).collect()
}

#[test]
fn the_nearest_page_comes_first() {
    let mut fixture = with_pages();
    assert_eq!(positions(&mut fixture, "back"), [2, 1, 0]);
    assert_eq!(positions(&mut fixture, "forward"), [4]);
    fixture.send(&json!({"type": "goToStep", "id": 1, "position": 1}));
    let calls = fixture.calls();
    assert_eq!(calls.last().unwrap(), "go to page 1 of 1");
}

#[test]
fn an_empty_tab_has_no_address() {
    let mut fixture = with_pages();
    fixture.send(&json!({"type": "openMenu", "menu": "back", "anchor": anchor()}));
    fixture.take();
    fixture.send(&json!({"type": "describeSteps"}));
    let (_, messages) = fixture.take();
    let expected = json!({"position": 0, "url": "", "title": "", "icon": Value::Null});
    assert_eq!(messages[0]["steps"]["pages"][2], expected);
}

#[test]
fn without_pages_no_menu_opens() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "openMenu", "menu": "back", "anchor": anchor()}));
    assert!(fixture.calls().is_empty());
}
