//! What users notice of the module, in a simulated browser.
#![expect(clippy::unwrap_used, reason = "helpers of tests may fail like tests")]

use std::sync::Arc;

use meow_module_api::{
    Event, Grants, StartReason, StopReason,
    event::TabActivation,
    host::ModuleRunner,
    tabs::{TabId, Timestamp, WindowId},
    testing::TestHost,
};
use meow_module_tidy_tabs::MODULE;

const MINUTE: u64 = 60 * 1000;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
/// A Friday at 17 o'clock.
const FRIDAY: u64 = 100 * DAY;

struct Browser {
    host: Arc<TestHost>,
    module: ModuleRunner,
}

impl Browser {
    fn new(host: Arc<TestHost>) -> Self {
        let manifest = MODULE.manifest();
        let grants = Grants::new(manifest.permissions.clone());
        let create = || MODULE.create();
        let reason = StartReason::Normal;
        let module = ModuleRunner::start(manifest, create, host.clone(), grants, &reason).unwrap();
        Self { host, module }
    }

    /// Two tabs of a website and a single one, all used at this time, and a visible one.
    fn with_tabs(at: u64) -> Self {
        let host = Arc::new(TestHost::new());
        for setting in MODULE.manifest().contributes.settings {
            host.set_setting(&setting.key, setting.kind.default_value());
        }
        for url in [
            "https://a.example/1",
            "https://a.example/2",
            "https://b.example/",
            "https://c.example/",
        ] {
            let tab = host.add_tab(url);
            host.update_tab(tab, |info| {
                info.key = tab.raw();
                info.active = tab.raw() == 4;
                info.last_active = Timestamp(at);
            });
        }
        Self::new(host)
    }

    /// The user does something at this time. Returns what the module does.
    fn use_at(&mut self, time: u64) -> Vec<String> {
        let before = self.host.calls().len();
        self.module
            .deliver(&Event::UserActive(Timestamp(time)))
            .unwrap();
        self.host.calls().split_off(before)
    }

    /// Twice within the time that the module waits first.
    fn begin_at(&mut self, time: u64) -> Vec<String> {
        assert_eq!(self.use_at(time), Vec::<String>::new());
        self.use_at(time + MINUTE)
    }

    fn show(&mut self, tab: u64, time: u64) {
        let id = TabId::from_raw(tab);
        self.host
            .update_tab(id, |info| info.last_active = Timestamp(time));
        let activation = TabActivation::new(id, WindowId::from_raw(1));
        self.module
            .deliver(&Event::TabActivated(activation))
            .unwrap();
    }

    fn restart(self) -> Self {
        self.module.stop(StopReason::Shutdown).unwrap();
        Self::new(self.host)
    }
}

#[test]
fn unused_tabs_fall_asleep_after_two_hours() {
    let mut browser = Browser::with_tabs(FRIDAY);
    browser.begin_at(FRIDAY);
    for step in 1..12 {
        assert!(browser.use_at(FRIDAY + step * 10 * MINUTE).is_empty());
    }
    let calls = browser.use_at(FRIDAY + 2 * HOUR + MINUTE);
    assert_eq!(calls, ["tabs.sleep 1", "tabs.sleep 2", "tabs.sleep 3"]);
    assert!(browser.use_at(FRIDAY + 3 * HOUR).is_empty());
}

#[test]
fn a_tab_that_stays_awake_is_asked_about_again_after_an_hour() {
    let mut browser = Browser::with_tabs(FRIDAY);
    browser.begin_at(FRIDAY);
    let mut calls = Vec::new();
    for step in 1..=18 {
        let time = FRIDAY + step * 10 * MINUTE + MINUTE;
        let more = browser.use_at(time).into_iter();
        calls.extend(more.map(|call| (step, call)));
        // The page is in use.
        browser
            .host
            .update_tab(TabId::from_raw(2), |tab| tab.asleep = false);
    }
    let expected = [(12, 1), (12, 2), (12, 3), (18, 2)];
    let expected = expected.map(|(step, tab)| (step, format!("tabs.sleep {tab}")));
    assert_eq!(calls, expected);
}

#[test]
fn tabs_from_friday_evening_are_there_on_monday_and_close_later() {
    let mut browser = Browser::with_tabs(FRIDAY);
    browser.begin_at(FRIDAY);
    let mut browser = browser.restart();
    let monday = FRIDAY + 2 * DAY + 16 * HOUR;
    assert!(browser.begin_at(monday).is_empty());
    let mut calls = Vec::new();
    for step in 1..=8 * 6 {
        assert!(calls.is_empty());
        calls = browser.use_at(monday + step * 10 * MINUTE + MINUTE);
        calls.retain(|call| call.starts_with("tabs.close"));
    }
    assert_eq!(calls, ["tabs.close_unused 1,2,3 2"]);
}

#[test]
fn nothing_moves_right_after_a_break() {
    let mut browser = Browser::with_tabs(FRIDAY);
    browser.begin_at(FRIDAY);
    browser.use_at(FRIDAY + 14 * HOUR);
    let calls = browser.begin_at(FRIDAY + 28 * HOUR);
    assert_eq!(calls, ["tabs.close_unused 1,2,3 2"]);
}

#[test]
fn a_first_start_with_old_tabs_closes_nothing() {
    let mut browser = Browser::with_tabs(FRIDAY);
    browser.host.update_tab(TabId::from_raw(4), |tab| {
        tab.last_active = Timestamp(FRIDAY + 9 * DAY);
    });
    assert!(browser.begin_at(FRIDAY + 9 * DAY + 2 * MINUTE).is_empty());
}

#[test]
fn using_one_of_two_tabs_keeps_the_other() {
    let mut browser = Browser::with_tabs(FRIDAY);
    browser.begin_at(FRIDAY);
    for (tab, minute) in [(1, 1), (3, 2), (1, 3), (3, 4)] {
        browser.show(tab, FRIDAY + minute * MINUTE);
    }
    for step in 1..=12 {
        browser.show(3, FRIDAY + step * 10 * MINUTE);
        let calls = browser.use_at(FRIDAY + step * 10 * MINUTE + MINUTE);
        assert!(calls.iter().all(|call| call == "tabs.sleep 2"));
    }
    let mut browser = browser.restart();
    let calls = browser.begin_at(FRIDAY + 2 * HOUR + 15 * MINUTE);
    assert!(calls.is_empty());
}

#[test]
fn a_pinned_tab_that_loaded_after_the_start_sleeps_two_hours_later() {
    let mut browser = Browser::with_tabs(FRIDAY);
    browser.host.set_setting("sleep-pinned", true);
    browser
        .host
        .update_tab(TabId::from_raw(1), |tab| tab.pinned = true);
    let start = FRIDAY + 5 * HOUR;
    browser.show(4, start);
    let mut calls = Vec::new();
    for step in 0..=13 {
        let more = browser.use_at(start + step * 10 * MINUTE).into_iter();
        calls.extend(more.filter(|call| call == "tabs.sleep 1").map(|_| step));
    }
    assert_eq!(calls, [13]);
}
