use serde_json::json;

use super::{
    fixture::Fixture,
    profiles::{TEMPORARY, two_open_profiles},
};
use crate::WindowEvent;

#[test]
fn changed_update_settings_apply_at_once_and_reach_every_window() {
    let mut fixture = two_open_profiles();
    let settings = json!({"mode": "off", "channel": "beta"});
    fixture.send(&json!({"type": "setUpdateSettings", "settings": settings}));
    assert_eq!(fixture.calls(), ["updates Off"]);
    fixture.send(&json!({"type": "setUpdateSettings", "settings": settings}));
    assert_eq!(fixture.told("updatesChanged"), [1, 2]);
}

#[test]
fn a_restart_closes_every_window() {
    let mut fixture = two_open_profiles();
    fixture.send(&json!({"type": "restartToUpdate"}));
    let mut calls = fixture.calls();
    calls.sort();
    let expected = [
        "close popup in 1",
        "close window 1",
        "close window 2",
        "restart Some(Update)",
    ];
    assert_eq!(calls, expected);
}

#[test]
fn meow_stays_closed_if_a_page_prevented_the_restart_before() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "restartToUpdate"}));
    fixture.take();
    fixture.window(1, WindowEvent::CloseRequested);
    assert_eq!(fixture.calls(), ["restart None", "close window 1"]);
}

#[test]
fn a_restart_warns_while_a_private_window_is_open() {
    let mut fixture = two_open_profiles();
    fixture.send(&json!({"type": "openPrivateWindow"}));
    assert_eq!(fixture.told("updatesChanged"), [1, 2]);
    fixture.ready(TEMPORARY);
    fixture.window(3, WindowEvent::Closed);
    assert_eq!(fixture.told("updatesChanged"), [1, 2]);
}
