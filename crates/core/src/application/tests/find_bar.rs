//! The search on the page of a tab.

use meow_module_api::tabs::Transition;
use serde_json::{Value, json};

use super::fixture::Fixture;
use crate::{FindCommand, FindResult, FindStep, FindText, NavigationStep, TabEvent};

impl Fixture {
    fn send_find(&mut self, command: &Value) -> Vec<String> {
        self.take();
        self.send(&json!({"type": "find", "id": 1, "command": command}));
        self.take().0
    }

    fn request_find(&mut self, tab: u32, step: FindStep) -> Vec<String> {
        self.take();
        self.tab(tab, TabEvent::FindRequested(step));
        self.take().0
    }

    fn load(&mut self, transition: Transition) -> Vec<String> {
        self.take();
        let address = "https://a.example/".to_owned();
        let committed = NavigationStep::Committed {
            address,
            transition,
        };
        for step in [committed, NavigationStep::Finished { status: Some(200) }] {
            self.tab(1, TabEvent::Navigation(step));
        }
        self.take().0
    }

    fn found(&mut self, count: u32, current: u32) {
        self.tab(1, TabEvent::FindResult(FindResult { count, current }));
    }

    /// The page of the bar shows this input.
    fn focus_find_bar(&mut self, input: &Value) -> Vec<String> {
        self.send_find(&json!({"type": "focus", "input": input}))
    }

    fn describe_find_bar(&mut self) -> Value {
        self.take();
        self.send(&json!({"type": "find", "id": 1, "command": {"type": "describe"}}));
        self.take().1.pop().unwrap()["bar"].take()
    }
}

#[test]
fn a_search_goes_on_until_the_bar_closes_and_starts_with_its_text_again() {
    let mut fixture = Fixture::new();
    let opened = fixture.request_find(1, FindStep::Stay);
    assert_eq!(opened, ["open find bar of 1 with \"\""]);
    fixture.focus_find_bar(&json!({"text": "", "isSelected": true}));
    let search = json!({"type": "search", "text": "train"});
    assert_eq!(fixture.send_find(&search), ["find train in 1: Next"]);
    let next = fixture.request_find(1, FindStep::Next);
    assert_eq!(next, ["find train in 1: Next"]);
    let previous = fixture.send_find(&json!({"type": "previous"}));
    assert_eq!(previous, ["find train in 1: Previous"]);
    let focused = fixture.request_find(1, FindStep::Stay);
    assert_eq!(focused, ["focus find bar of 1"]);
    let closed = fixture.send_find(&json!({"type": "close"}));
    assert_eq!(closed, ["close find bar of 1"]);
    assert!(fixture.send_find(&search).is_empty());

    let opened = fixture.request_find(1, FindStep::Stay);
    assert_eq!(
        opened,
        ["open find bar of 1 with \"train\"", "find train in 1: Stay"]
    );
}

#[test]
fn another_page_closes_the_bar_and_a_reload_searches_again() {
    let mut fixture = Fixture::new();
    fixture.request_find(1, FindStep::Stay);
    fixture.send_find(&json!({"type": "search", "text": "train"}));
    fixture.found(2, 1);
    let result = json!({"count": 2, "current": 1});
    assert_eq!(fixture.describe_find_bar()["result"], result);

    let reloaded = fixture.load(Transition::Reload);
    let again = ["stop finding in 1", "find train in 1: Stay"];
    assert_eq!(reloaded, again);
    assert_eq!(fixture.describe_find_bar()["result"], Value::Null);

    assert_eq!(fixture.load(Transition::Link), ["close find bar of 1"]);
    // An answer to the search that is over.
    fixture.take();
    fixture.found(2, 1);
    assert!(fixture.take().1.is_empty());
}

#[test]
fn what_the_user_types_while_the_bar_loads_gets_into_it() {
    let mut fixture = Fixture::new();
    fixture.request_find(1, FindStep::Stay);
    let mut input = fixture.describe_find_bar()["input"].take();
    assert_eq!(input, json!({"text": "", "isSelected": true}));

    for text in ["f", "fe"] {
        fixture.take();
        let text = FindText(text.to_owned());
        fixture.tab(1, TabEvent::FindTyped(FindCommand::Search { text }));
        let mut bar = fixture.take().1.pop().unwrap()["bar"].take();
        // The focus has to wait until the bar shows everything.
        assert!(fixture.focus_find_bar(&input).is_empty());
        input = bar["input"].take();
    }
    assert_eq!(input, json!({"text": "fe", "isSelected": false}));
    assert!(fixture.request_find(1, FindStep::Stay).is_empty());
    fixture.take();
    fixture.tab(1, TabEvent::FindTyped(FindCommand::Next));
    assert_eq!(fixture.take().0, ["find fe in 1: Next"]);

    assert_eq!(fixture.focus_find_bar(&input), ["focus find bar of 1"]);
}

#[test]
fn escape_closes_the_bar_while_it_loads() {
    let mut fixture = Fixture::new();
    fixture.request_find(1, FindStep::Stay);
    fixture.take();
    fixture.tab(1, TabEvent::FindTyped(FindCommand::Close));
    assert_eq!(fixture.take().0, ["close find bar of 1"]);
}
