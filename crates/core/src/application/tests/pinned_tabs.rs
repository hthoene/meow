//! Pinned tabs that load by themselves after a start.

use serde_json::json;

use super::fixture::Fixture;
use crate::{ProfileEvent, ProfileId, Reminder, TabChange, TabEvent, TabId, WindowEvent};

impl Fixture {
    fn loaded(&mut self, tab: u32) {
        let change = TabChange::Loading {
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        };
        self.tab(tab, TabEvent::Changed(change));
    }

    fn remind(&mut self, reminder: Reminder) {
        self.profile(ProfileId::FIRST, ProfileEvent::Reminded(reminder));
    }

    /// The visible page had time to appear.
    fn pause(&mut self) {
        self.remind(Reminder::LoadPinnedTabs);
    }

    fn pin(&mut self, tab: u32) {
        self.send(&json!({"type": "pinTab", "id": tab, "pinned": true}));
    }

    /// A start with the pinned tabs a, b and c, which are the first three, and d and e. The last one is
    /// visible.
    fn with_pinned_tabs(change: impl FnOnce(&mut Self)) -> Self {
        let mut fixture = Self::with_tabs();
        for name in ["d", "e"] {
            fixture.open(1, &format!("https://{name}.example/"));
        }
        for tab in [2, 3, 4] {
            fixture.pin(tab);
        }
        change(&mut fixture);
        fixture.close(1, &[2, 3, 4, 5, 6]);
        fixture.start_again()
    }
}

#[test]
fn pinned_tabs_load_after_the_visible_page_and_the_others_do_not() {
    let mut fixture = Fixture::with_pinned_tabs(|_| {});
    fixture.draw(1);
    assert_eq!(fixture.bar(1), ["(a)", "(b)", "(c)", "(d)", "e*"]);
    fixture.pause();
    assert_eq!(fixture.bar(1), ["(a)", "(b)", "(c)", "(d)", "e*"]);
    fixture.loaded(5);
    assert_eq!(fixture.bar(1), ["(a)", "(b)", "(c)", "(d)", "e*"]);
    fixture.pause();
    let calls = fixture.calls();
    assert_eq!(
        calls,
        [
            "open https://a.example/ in 1",
            "open https://b.example/ in 1"
        ]
    );
    fixture.loaded(5);
    assert_eq!(fixture.bar(1), ["a", "b", "(c)", "(d)", "e*"]);
    fixture.loaded(2);
    assert_eq!(fixture.bar(1), ["a", "b", "c", "(d)", "e*"]);
    fixture.loaded(1);
    fixture.loaded(3);
    assert_eq!(fixture.bar(1), ["a", "b", "c", "(d)", "e*"]);
}

#[test]
fn pinned_tabs_wait_until_the_window_is_visible() {
    let mut fixture = Fixture::with_pinned_tabs(|_| {});
    fixture.loaded(5);
    fixture.pause();
    assert_eq!(fixture.bar(1), ["(a)", "(b)", "(c)", "(d)", "e*"]);
    fixture.draw(1);
    fixture.pause();
    assert_eq!(fixture.bar(1), ["a", "b", "(c)", "(d)", "e*"]);
}

#[test]
fn a_page_that_never_ends_loading_does_not_stop_pinned_tabs() {
    let mut fixture = Fixture::with_pinned_tabs(|_| {});
    fixture.draw(1);
    for (tab, bar) in [
        (5, ["a", "b", "(c)", "(d)", "e*"]),
        (1, ["a", "b", "c", "(d)", "e*"]),
    ] {
        fixture.remind(Reminder::LoadsTooLong(TabId(tab)));
        fixture.pause();
        assert_eq!(fixture.bar(1), bar);
    }
}

#[test]
fn pinned_tabs_stay_asleep_if_the_user_wants_that() {
    let mut fixture = Fixture::with_pinned_tabs(|fixture| {
        let settings = json!({"loadPinned": false});
        fixture.send(&json!({"type": "setTabSettings", "settings": settings}));
    });
    fixture.draw(1);
    fixture.loaded(5);
    fixture.pause();
    assert_eq!(fixture.bar(1), ["(a)", "(b)", "(c)", "(d)", "e*"]);
}

#[test]
fn pinned_tabs_wait_for_the_visible_pages_of_all_windows() {
    let mut fixture = Fixture::with_two_windows();
    fixture.pin(3);
    fixture.focus(2);
    fixture.close(1, &[1, 3, 4, 5]);
    fixture.close(2, &[2]);
    let mut fixture = fixture.start_again();
    fixture.loaded(1);
    fixture.draw(1);
    fixture.draw(2);
    fixture.pause();
    assert_eq!(fixture.bar(2), ["(a)", "(b)", "c*"]);
    fixture.loaded(4);
    fixture.pause();
    assert_eq!(fixture.bar(2), ["a", "(b)", "c*"]);
}

#[test]
fn nothing_loads_in_a_window_that_closes() {
    let mut fixture = Fixture::with_pinned_tabs(|_| {});
    fixture.draw(1);
    fixture.window(1, WindowEvent::CloseRequested);
    fixture.loaded(5);
    fixture.pause();
    assert_eq!(fixture.bar(1), ["(a)", "(b)", "(c)", "(d)", "e*"]);
    // The page asked, and the user stayed.
    fixture.send(&json!({"type": "activateTab", "id": 4}));
    assert_eq!(fixture.bar(1), ["a", "b", "(c)", "d*", "e"]);
}
