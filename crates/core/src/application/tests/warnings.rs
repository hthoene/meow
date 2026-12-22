use std::sync::Arc;

use meow_module_api::{
    UrlPattern,
    navigation::{NavigationGuard, Threat, Visit, Warning},
};
use serde_json::json;

use super::fixture::Fixture;
use crate::{TabChange, TabEvent};

/// A dangerous page wanted to open.
fn blocked() -> TabEvent {
    TabEvent::PageBlocked {
        address: "https://login.bad.example/?a".to_owned(),
        warning: Warning::new("bad.example", Threat::Phishing).source("List"),
    }
}

fn loaded(can_go_back: bool) -> TabEvent {
    TabEvent::Changed(TabChange::Loading {
        loading: false,
        can_go_back,
        can_go_forward: false,
    })
}

#[test]
fn a_dangerous_page_makes_way_for_a_warning() {
    let mut fixture = Fixture::new();
    fixture.tab(1, blocked());
    assert_eq!(fixture.calls(), ["navigate 1 meow://warning/?1"]);

    fixture.send(&json!({"type": "describeWarning", "id": 1}));
    let (_, messages) = fixture.take();
    let warning = json!({
        "id": 1,
        "site": "bad.example",
        "threat": "phishing",
        "source": "List",
        "continueMinutes": null,
    });
    assert_eq!(messages, [json!({"type": "warning", "warning": warning})]);
}

#[test]
fn continuing_opens_the_whole_address() {
    let mut fixture = Fixture::new();
    fixture.tab(1, blocked());
    fixture.take();
    fixture.send(&json!({"type": "ignoreWarning", "id": 1}));
    let (calls, messages) = fixture.take();
    assert!(calls.is_empty());
    let address = "https://login.bad.example/?a";
    let expected = json!({"type": "warningIgnored", "id": 1, "address": address});
    assert_eq!(messages, [expected]);
}

#[test]
fn leaving_goes_back_closes_the_tab_or_empties_the_last_one() {
    let mut fixture = Fixture::new();
    fixture.tab(1, blocked());
    fixture.take();
    let leave = json!({"type": "leaveWarning", "id": 1});
    fixture.send(&leave);
    assert_eq!(fixture.calls(), ["navigate 1 about:blank"]);

    fixture.tab(1, loaded(true));
    fixture.send(&leave);
    assert_eq!(fixture.calls(), ["back 1"]);

    fixture.tab(1, loaded(false));
    fixture.send(&json!({"type": "newTab"}));
    fixture.take();
    fixture.send(&leave);
    assert_eq!(fixture.calls(), ["close 1"]);
}

struct Guard;

impl NavigationGuard for Guard {
    fn check(&self, visit: &Visit<'_>) -> Option<Warning> {
        (visit.host == "bad.example").then(|| Warning::new(visit.host, Threat::Phishing))
    }
}

#[test]
fn leaving_does_not_return_to_a_page_that_is_dangerous_as_well() {
    let mut fixture = Fixture::new();
    let hooks = fixture.engine.0.borrow().profiles[0].hooks.clone();
    hooks.add(
        usize::MAX,
        "guard".into(),
        [UrlPattern::all()].as_slice().into(),
    );
    hooks.update(usize::MAX, |hooks| hooks.set_guard(Some(Arc::new(Guard))));

    let address = TabChange::Address("https://bad.example/".to_owned());
    fixture.tab(1, TabEvent::Changed(address));
    fixture.tab(1, blocked());
    fixture.tab(1, loaded(true));
    fixture.take();
    fixture.send(&json!({"type": "leaveWarning", "id": 1}));
    assert_eq!(fixture.calls(), ["navigate 1 about:blank"]);
}

#[test]
fn a_closed_tab_takes_its_warnings_along() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "newTab"}));
    fixture.tab(2, blocked());
    fixture.tab(2, TabEvent::Closed);
    fixture.take();
    fixture.send(&json!({"type": "ignoreWarning", "id": 1}));
    assert!(fixture.take().1.is_empty());
}
