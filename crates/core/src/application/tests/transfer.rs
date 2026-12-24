//! Tabs move to other windows with their pages.

use serde_json::{Value, json};

use super::{
    fixture::{Fixture, anchor},
    private_windows::with_private_window,
};
use crate::{Point, TabEvent, WindowEvent};

impl Fixture {
    fn transfer(&mut self, window: u32, command: &Value) {
        self.send_from(window, &json!({"type": "transfer", "command": command}));
    }

    fn move_tab(&mut self, tab: u32, window: Option<u32>) {
        self.transfer(1, &json!({"type": "move", "id": tab, "window": window}));
    }

    /// The position is in the interface of `over`, or nowhere in particular.
    fn drag(&mut self, tab: u32, over: Option<u32>) {
        let x = over.map_or(-1, |window| i64::from(window) * 1000);
        let drag = json!({
            "type": "drag", "id": tab, "pointer": {"x": x, "y": 20}, "width": 200, "height": 32,
        });
        self.transfer(1, &drag);
    }

    /// Moves a tab to a third window, so that the order of use is 3, 1, 2.
    fn with_third_window(tab: u32) -> Self {
        let mut fixture = Self::with_two_windows();
        fixture.focus(1);
        fixture.move_tab(tab, None);
        fixture.draw(3);
        fixture.focus(3);
        fixture.take();
        fixture
    }

    fn menu(&mut self, window: u32, topic: &Value) -> Value {
        let open = json!({"type": "openTabMenu", "topic": topic, "anchor": anchor()});
        self.send_from(window, &open);
        self.take();
        self.send_from(window, &json!({"type": "describeTabMenu", "topic": null}));
        self.messages("tabMenu")[0]["menu"]["content"].clone()
    }
}

#[test]
fn a_tab_moves_without_loading_again() {
    let mut fixture = Fixture::with_two_windows();
    assert_eq!(fixture.bar(1), ["", "a", "b", "c*"]);
    assert_eq!(fixture.bar(2), ["d*"]);
    fixture.take();
    fixture.move_tab(5, Some(2));
    // The next page appears before this one leaves.
    assert_eq!(
        fixture.calls(),
        ["show 4", "move 5 to 2", "focus window 2", "show 5"]
    );
    assert_eq!(fixture.bar(1), ["", "a", "b*"]);
    assert_eq!(fixture.bar(2), ["d", "c*"]);
    // It is no closed one.
    fixture.send(&json!({"type": "reopenTab", "id": null}));
    assert_eq!(fixture.bar(1), ["", "a", "b*"]);
}

#[test]
fn a_window_closes_with_its_last_tab() {
    let mut fixture = Fixture::with_two_windows();
    fixture.take();
    fixture.transfer(2, &json!({"type": "move", "id": 2, "window": 1}));
    let calls = fixture.calls();
    assert_eq!(calls[0], "move 2 to 1");
    assert_eq!(calls.last().unwrap(), "close window 2");
    fixture.window(2, WindowEvent::Closed);
    assert_eq!(fixture.bar(1), ["", "a", "b", "c", "d*"]);
}

#[test]
fn a_tab_gets_a_window_of_its_own() {
    let mut fixture = Fixture::with_two_windows();
    fixture.take();
    fixture.move_tab(4, None);
    assert_eq!(fixture.calls(), ["open window in 1", "move 4 to 3"]);
    fixture.draw(3);
    assert!(fixture.calls().contains(&"show 4".to_owned()));
    assert_eq!(fixture.bar(3), ["b*"]);
    // The only tab already has one.
    fixture.take();
    fixture.transfer(3, &json!({"type": "move", "id": 4, "window": null}));
    assert!(fixture.calls().is_empty());
}

#[test]
fn a_moved_tab_stays_pinned_or_joins_its_website() {
    let mut fixture = Fixture::with_two_windows();
    fixture.open(1, "https://d.example/2");
    fixture.send(&json!({"type": "pinTab", "id": 4, "pinned": true}));
    assert_eq!(fixture.bar(1), ["b", "", "a", "c", "d2*"]);
    fixture.move_tab(6, Some(2));
    fixture.move_tab(4, Some(2));
    assert_eq!(fixture.bar(2), ["b*", "d>d", "d2>d"]);
}

#[test]
fn the_window_below_the_pointer_takes_the_tab() {
    let mut fixture = Fixture::with_two_windows();
    fixture.take();
    fixture.drag(4, Some(2));
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["prepare the image in 1"]);
    let incoming = json!({"pointer": {"x": 0.0, "y": 20.0}, "pinned": false, "dropped": false});
    assert_eq!(messages, [json!({"type": "tabIncoming", "tab": incoming})]);
    fixture.transfer(1, &json!({"type": "describeImage"}));
    assert_eq!(fixture.calls(), ["show the image in 1"]);
    fixture.drag(4, None);
    assert_eq!(
        fixture.messages("tabIncoming"),
        [json!({"type": "tabIncoming", "tab": null})]
    );
    fixture.drag(4, Some(2));
    fixture.take();
    fixture.transfer(1, &json!({"type": "drop"}));
    let dropped = &fixture.messages("tabIncoming")[0]["tab"]["dropped"];
    assert_eq!(*dropped, json!(true));
    fixture.transfer(2, &json!({"type": "take", "before": 2}));
    assert_eq!(fixture.bar(2), ["b*", "d"]);
    assert_eq!(fixture.bar(1), ["", "a", "c*"]);
}

#[test]
fn a_tab_that_nothing_takes_opens_a_window_there() {
    let mut fixture = Fixture::with_two_windows();
    fixture.drag(4, None);
    fixture.take();
    fixture.transfer(1, &json!({"type": "drop"}));
    let calls = fixture.calls();
    assert_eq!(calls[0], "close the image in 1");
    assert!(calls[1].starts_with("open window in 1"));
    assert_eq!(calls[2], "move 4 to 3");
}

#[test]
fn a_tab_that_does_not_move_returns_to_its_place() {
    let mut fixture = Fixture::with_two_windows();
    fixture.drag(4, Some(2));
    fixture.transfer(1, &json!({"type": "cancel"}));
    fixture.take();
    fixture.transfer(1, &json!({"type": "drop"}));
    fixture.transfer(2, &json!({"type": "take", "before": null}));
    assert_eq!(fixture.take(), (vec![], vec![]));
    // The window below closes before it can answer.
    fixture.drag(4, Some(2));
    fixture.transfer(1, &json!({"type": "drop"}));
    fixture.close(2, &[2]);
    assert_eq!(
        fixture.messages("tabMoved"),
        [json!({"type": "tabMoved", "id": 4, "index": 2})]
    );
    // The only tab of the last window has nowhere to go.
    for tab in [1, 3, 5] {
        fixture.send(&json!({"type": "closeTab", "id": tab}));
        fixture.tab(tab, TabEvent::Closed);
    }
    fixture.drag(4, None);
    fixture.transfer(1, &json!({"type": "drop"}));
    assert_eq!(fixture.messages("tabMoved").len(), 1);
}

#[test]
fn the_menu_offers_the_other_windows() {
    let mut fixture = Fixture::with_two_windows();
    let menu = fixture.menu(1, &json!({"type": "tab", "id": 4}));
    assert_eq!(menu["transfer"], json!("windows"));
    let menu = fixture.menu(1, &json!({"type": "windows", "id": 4}));
    assert_eq!(menu["canLeave"], json!(true));
    let [window] = menu["windows"].as_array().unwrap().as_slice() else {
        panic!("there is one other window");
    };
    assert_eq!((&window["id"], &window["others"]), (&json!(2), &json!(0)));
    assert_eq!(window["tab"]["url"], json!("https://d.example/"));
}

#[test]
fn a_window_takes_all_tabs_of_another_one() {
    let mut fixture = Fixture::with_two_windows();
    fixture.open(2, "https://a.example/2");
    fixture.send(&json!({"type": "pinTab", "id": 4, "pinned": true}));
    fixture.send_from(2, &json!({"type": "pinTab", "id": 2, "pinned": true}));
    assert_eq!(fixture.bar(1), ["b", "", "a", "c*"]);
    assert_eq!(fixture.bar(2), ["d", "a2*"]);
    fixture.take();
    fixture.transfer(1, &json!({"type": "merge", "window": 2}));
    // Nothing else appears, and nothing loads again.
    assert_eq!(
        fixture.calls(),
        [
            "move 2 to 1",
            "move 6 to 1",
            "focus window 1",
            "close window 2"
        ]
    );
    fixture.window(2, WindowEvent::Closed);
    assert_eq!(fixture.bar(1), ["b", "d", "", "a>a", "a2>a", "c*"]);
    let menu = fixture.menu(1, &json!({"type": "bar"}));
    let expected = json!({"type": "bar", "canReopen": false, "otherWindows": 0});
    assert_eq!(menu, expected);
}

#[test]
fn a_window_takes_the_tabs_of_all_others() {
    let mut fixture = Fixture::with_third_window(4);
    let menu = fixture.menu(3, &json!({"type": "bar"}));
    assert_eq!(menu["otherWindows"], json!(2));
    let menu = fixture.menu(3, &json!({"type": "merge"}));
    let windows = menu["windows"].as_array().unwrap().iter();
    let windows: Vec<_> = windows
        .map(|window| (window["id"].clone(), window["others"].clone()))
        .collect();
    assert_eq!(windows, [(json!(1), json!(2)), (json!(2), json!(0))]);
    fixture.transfer(3, &json!({"type": "merge", "window": null}));
    let calls = fixture.calls();
    assert!(calls.ends_with(&["close window 1".to_owned(), "close window 2".to_owned()]));
    assert_eq!(fixture.bar(3), ["b*", "", "a", "c", "d"]);
}

#[test]
fn a_window_that_closes_keeps_its_tabs() {
    let mut fixture = Fixture::with_two_windows();
    fixture.window(2, WindowEvent::CloseRequested);
    let menu = fixture.menu(1, &json!({"type": "bar"}));
    assert_eq!(menu["otherWindows"], json!(0));
    fixture.take();
    fixture.transfer(1, &json!({"type": "merge", "window": 2}));
    let calls = fixture.calls();
    assert!(
        !calls.iter().any(|call| call.starts_with("move")),
        "{calls:?}"
    );
}

#[test]
fn private_windows_and_other_profiles_stay_apart() {
    let mut fixture = with_private_window();
    for window in [1, 2, 3] {
        let menu = fixture.menu(window, &json!({"type": "bar"}));
        assert_eq!(menu["otherWindows"], json!(0));
    }
    fixture.take();
    fixture.transfer(3, &json!({"type": "merge", "window": 2}));
    let calls = fixture.calls();
    assert!(
        !calls.iter().any(|call| call.starts_with("move")),
        "{calls:?}"
    );
}

#[test]
fn the_interface_hears_of_clicks_beside_the_tabs() {
    let mut fixture = Fixture::with_two_windows();
    fixture.take();
    let pointer = Point { x: 700.0, y: 20.0 };
    fixture.window(2, WindowEvent::TitleBarClicked(pointer));
    let expected = json!({"type": "titleBarClicked", "pointer": {"x": 700.0, "y": 20.0}});
    assert_eq!(fixture.messages("titleBarClicked"), [expected]);
}
