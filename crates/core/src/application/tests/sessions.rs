//! Tabs that return: after a start, after an update and after they were closed.

use std::{fs, rc::Rc};

use serde_json::{Value, json};

use super::{
    fixture::{Fixture, wait},
    profiles::{SECOND, two_open_profiles},
};
use crate::{
    Area, PagePlace, ProfileEvent, ProfileId, Reminder, TabChange, TabEvent, WindowEvent,
    WindowPlace,
};

const DAY: u64 = 24 * 60 * 60 * 1000;

impl Fixture {
    pub(super) fn open(&mut self, window: u32, address: &str) {
        let event = WindowEvent::PageRequested {
            address: address.to_owned(),
            place: PagePlace::Tab { foreground: true },
            source: None,
        };
        self.window(window, event);
    }

    /// A visible window with the tabs a, b and c. The empty tab before them is gone.
    pub(super) fn with_tabs() -> Self {
        let mut fixture = Self::new();
        for name in ["a", "b", "c"] {
            fixture.open(1, &format!("https://{name}.example/"));
        }
        fixture.send(&json!({"type": "closeTab", "id": 1}));
        fixture.tab(1, TabEvent::Closed);
        fixture.take();
        fixture
    }

    /// Window 1 with the tabs a to c and window 2 with the tab d.
    pub(super) fn with_two_windows() -> Self {
        let mut fixture = Self::start(Rc::new(tempfile::tempdir().unwrap()), &[]);
        fixture.relaunch(&["https://d.example/"]);
        fixture.ready(ProfileId::FIRST);
        fixture.draw(1);
        fixture.draw(2);
        for name in ["a", "b", "c"] {
            fixture.open(1, &format!("https://{name}.example/"));
        }
        fixture.focus(1);
        fixture.focus(2);
        fixture
    }

    fn state(&mut self, window: u32) -> Value {
        self.take();
        self.send_from(window, &json!({"type": "ready"}));
        self.take().1[0]["state"].clone()
    }

    /// The addresses in the bar, with a star for the visible one and brackets around sleeping ones.
    /// Behind an arrow, the group of the tab.
    pub(super) fn bar(&mut self, window: u32) -> Vec<String> {
        let state = self.state(window);
        let tabs = state["tabs"].as_array().unwrap().iter();
        tabs.map(|tab| {
            let name = tab["url"].as_str().unwrap();
            let name = name.trim_start_matches("https://").replace(".example/", "");
            let name = match tab["asleep"].as_bool() {
                Some(true) => format!("({name})"),
                _ => name,
            };
            let name = match tab["group"].as_str() {
                Some(group) => format!("{name}>{}", group.trim_end_matches(".example")),
                None => name,
            };
            let is_active = tab["id"] == state["activeTab"];
            if is_active { format!("{name}*") } else { name }
        })
        .collect()
    }

    /// The user closes a window, whose loaded tabs disappear one after the other.
    pub(super) fn close(&mut self, window: u32, tabs: &[u32]) {
        self.window(window, WindowEvent::CloseRequested);
        self.closed(window, tabs);
    }

    fn closed(&mut self, window: u32, tabs: &[u32]) {
        for tab in tabs {
            self.tab(*tab, TabEvent::Closed);
        }
        self.window(window, WindowEvent::Closed);
    }

    pub(super) fn start_again(self) -> Self {
        let mut fixture = self.restart(&[]);
        fixture.ready(ProfileId::FIRST);
        fixture
    }

    /// The user moves a window this far to the right.
    fn place(&mut self, window: u32, x: i32) {
        let area = Area {
            x,
            y: 0,
            width: 900,
            height: 700,
        };
        let place = WindowPlace {
            area,
            ..WindowPlace::default()
        };
        self.window(window, WindowEvent::Placed(place));
    }

    /// How far to the right each window opened, or none if the engine chose the place.
    fn opened_at(&self) -> Vec<Option<i32>> {
        let calls = self.calls().into_iter();
        let opened = calls.filter(|call| call.starts_with("open window"));
        opened
            .map(|call| {
                let (_, area) = call.split_once("Area { x: ")?;
                area.split(',').next()?.parse().ok()
            })
            .collect()
    }

    fn set_start(&mut self, start: &str) {
        let settings = json!({"start": start});
        self.send(&json!({"type": "setTabSettings", "settings": settings}));
    }
}

#[test]
fn tabs_return_in_order_and_load_when_they_are_shown() {
    let mut fixture = Fixture::with_tabs();
    fixture.tab(4, TabEvent::Changed(TabChange::Title("Third".to_owned())));
    fixture.send(&json!({"type": "pinTab", "id": 4, "pinned": true}));
    fixture.send(&json!({"type": "activateTab", "id": 3}));
    fixture.close(1, &[2, 3, 4]);

    let mut fixture = fixture.start_again();
    let opened = |fixture: &Fixture| {
        let calls = fixture.calls().into_iter();
        calls
            .filter(|call| call.starts_with("open https"))
            .collect::<Vec<_>>()
    };
    assert_eq!(opened(&fixture), ["open https://b.example/ in 1"]);
    let state = fixture.state(1);
    assert_eq!(state["tabs"][0]["title"], "Third");
    assert_eq!(state["tabs"][0]["pinned"], true);
    fixture.draw(1);
    assert!(opened(&fixture).is_empty());
    assert_eq!(fixture.bar(1), ["(c)", "(a)", "b*"]);
    fixture.send(&json!({"type": "activateTab", "id": 2}));
    assert_eq!(opened(&fixture), ["open https://a.example/ in 1"]);
    assert_eq!(fixture.bar(1), ["(c)", "a*", "b"]);
}

#[test]
fn addresses_of_the_start_open_next_to_the_tabs_of_the_last_time() {
    let mut fixture = Fixture::with_tabs();
    fixture.close(1, &[2, 3, 4]);
    let mut fixture = fixture.restart(&["https://d.example/", "https://e.example/"]);
    fixture.ready(ProfileId::FIRST);
    assert_eq!(fixture.bar(1), ["(a)", "(b)", "(c)", "d*", "(e)"]);
    fixture.draw(1);
    assert_eq!(fixture.bar(1), ["(a)", "(b)", "(c)", "d*", "e"]);
}

#[test]
fn a_window_with_sleeping_tabs_closes_once_the_loaded_ones_are_gone() {
    let mut fixture = Fixture::with_tabs();
    fixture.close(1, &[2, 3, 4]);
    let mut fixture = fixture.start_again();
    fixture.draw(1);
    fixture.window(1, WindowEvent::CloseRequested);
    fixture.take();
    fixture.tab(3, TabEvent::Closed);
    assert_eq!(fixture.calls(), ["close window 1"]);
}

#[test]
fn a_page_that_stays_keeps_its_window_and_the_lost_tabs_can_return() {
    let mut fixture = Fixture::with_tabs();
    fixture.window(1, WindowEvent::CloseRequested);
    fixture.tab(2, TabEvent::Closed);
    fixture.tab(4, TabEvent::Closed);
    fixture.take();
    // The question of the page was answered with staying.
    fixture.send(&json!({"type": "duplicateTab", "id": 3}));
    fixture.send(&json!({"type": "reopenTab"}));
    assert_eq!(fixture.bar(1), ["b>b", "b>b", "c*"]);
}

#[test]
fn every_window_returns_and_the_last_used_one_stays_in_front() {
    let mut fixture = Fixture::with_two_windows();
    // Both close shortly after each other, which means that the user leaves.
    fixture.close(1, &[1, 3, 4, 5]);
    wait(2000);
    fixture.close(2, &[2]);

    let mut fixture = fixture.start_again();
    assert_eq!(fixture.bar(1), ["d*"]);
    fixture.draw(1);
    assert_eq!(fixture.bar(2), ["(a)", "(b)", "c*"]);
    fixture.take();
    fixture.draw(2);
    assert_eq!(fixture.calls().last().unwrap(), "focus window 1");
    let menu = json!({"type": "describeTabMenu", "topic": {"type": "recentlyClosed"}});
    fixture.send(&menu);
    let messages = fixture.take().1;
    let content = &messages[0]["menu"]["content"];
    assert_eq!(content["tabs"].as_array().unwrap().len(), 0);
}

#[test]
fn windows_return_to_their_places() {
    let mut fixture = Fixture::with_two_windows();
    fixture.place(1, 100);
    fixture.place(2, 200);
    fixture.close(1, &[1, 3, 4, 5]);
    fixture.close(2, &[2]);

    let mut fixture = fixture.start_again();
    fixture.draw(1);
    assert_eq!(fixture.opened_at(), [Some(200), Some(100)]);
}

#[test]
fn a_start_without_the_old_tabs_keeps_the_place_of_the_window() {
    // The empty tab is nothing to return to.
    let mut fixture = Fixture::new();
    fixture.place(1, 100);
    fixture.close(1, &[1]);
    let mut fixture = fixture.start_again();
    assert_eq!(fixture.opened_at(), [Some(100)]);
    fixture.draw(1);

    fixture.set_start("newTab");
    fixture.open(1, "https://a.example/");
    fixture.place(1, 300);
    fixture.close(1, &[1, 2]);
    assert_eq!(fixture.start_again().opened_at(), [Some(300)]);
}

#[test]
fn a_window_that_closed_earlier_is_only_recently_closed() {
    let mut fixture = Fixture::with_two_windows();
    fixture.close(2, &[2]);
    wait(60_000);
    fixture.close(1, &[1, 3, 4, 5]);
    let mut fixture = fixture.start_again();
    fixture.draw(1);
    assert_eq!(fixture.bar(1), ["(a)", "(b)", "c*"]);
    fixture.send(&json!({"type": "reopenTab"}));
    assert_eq!(fixture.bar(1), ["(a)", "(b)", "c", "d*"]);
}

#[test]
fn an_update_brings_back_everything_even_if_meow_starts_empty() {
    let mut fixture = two_open_profiles();
    fixture.set_start("newTab");
    fixture.open(1, "https://a.example/");
    fixture.open(2, "https://b.example/");
    fixture.send(&json!({"type": "restartToUpdate"}));
    fixture.closed(1, &[1, 3]);
    fixture.closed(2, &[2, 4]);
    let mut fixture = fixture.restart(&[]);
    let opened: Vec<_> = {
        let log = fixture.engine.0.borrow();
        log.profiles.iter().map(|profile| profile.id).collect()
    };
    assert_eq!(opened, [SECOND, ProfileId::FIRST]);
    for (window, profile) in [(1, SECOND), (2, ProfileId::FIRST)] {
        fixture.ready(profile);
        fixture.draw(window);
    }
    assert_eq!(fixture.bar(1), ["b*"]);
    assert_eq!(fixture.bar(2), ["a*"]);
}

#[test]
fn an_empty_start_keeps_the_old_tabs_among_the_closed_ones() {
    let mut fixture = Fixture::with_tabs();
    fixture.set_start("newTab");
    fixture.close(1, &[2, 3, 4]);
    let mut fixture = fixture.start_again();
    fixture.draw(1);
    assert_eq!(fixture.bar(1), ["*"]);
    fixture.send(&json!({"type": "reopenTab"}));
    assert_eq!(fixture.bar(1), ["", "c*"]);
}

#[test]
fn a_closed_tab_returns_to_its_place() {
    let mut fixture = Fixture::with_tabs();
    fixture.send(&json!({"type": "closeTab", "id": 3}));
    fixture.tab(3, TabEvent::Closed);
    fixture.send(&json!({"type": "moveTab", "id": 4, "before": 2}));
    assert_eq!(fixture.bar(1), ["c*", "a"]);
    fixture.send(&json!({"type": "reopenTab"}));
    assert_eq!(fixture.bar(1), ["c", "a", "b*"]);
}

#[test]
fn closed_tabs_are_forgotten_after_three_days() {
    let mut fixture = Fixture::with_tabs();
    fixture.send(&json!({"type": "closeTab", "id": 3}));
    fixture.tab(3, TabEvent::Closed);
    wait(3 * DAY);
    fixture.close(1, &[2, 4]);
    let mut fixture = fixture.start_again();
    fixture.draw(1);
    fixture.send(&json!({"type": "reopenTab"}));
    assert_eq!(fixture.bar(1), ["(a)", "c*"]);
}

#[test]
fn closing_the_others_keeps_pinned_tabs_and_loads_nothing() {
    let mut fixture = Fixture::with_tabs();
    fixture.send(&json!({"type": "pinTab", "id": 4, "pinned": true}));
    fixture.take();
    fixture.send(&json!({"type": "closeOtherTabs", "id": 2}));
    assert_eq!(fixture.calls(), ["close 3"]);
    fixture.send(&json!({"type": "closeTabsAfter", "id": 4}));
    assert_eq!(fixture.calls(), ["close 2", "close 3"]);
}

#[test]
fn a_temporary_profile_stores_no_tabs() {
    let folder = Rc::new(tempfile::tempdir().unwrap());
    let mut fixture = Fixture::start(folder, &["--profile=temporary"]);
    let profile = fixture.engine.0.borrow().profiles[0].id;
    fixture.ready(profile);
    fixture.draw(1);
    fixture.open(1, "https://secret.example/");
    fixture.open(1, "https://other.example/");
    fixture.tab(2, TabEvent::Closed);
    fixture.send(&json!({"type": "reopenTab"}));
    assert_eq!(fixture.bar(1)[1..], ["secret*", "other"]);
    let root = fixture.folder.path().to_owned();
    fixture.profile(profile, ProfileEvent::Reminded(Reminder::SaveTabs));
    let folder = Rc::clone(&fixture.folder);
    drop(fixture.browser);
    let mut folders = vec![root];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let content = fs::read(&path).unwrap();
                assert!(!String::from_utf8_lossy(&content).contains("secret.example"));
            }
        }
    }
    drop(folder);
}
