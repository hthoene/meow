use std::path::Path;

use serde_json::{Value, json};

use super::{fixture::Fixture, profiles::two_open_profiles};
use crate::{
    DownloadFailure, DownloadId, DownloadReport, DownloadStatus, ProfileEvent, ProfileId, TabEvent,
    WindowEvent,
};

fn first_profile(fixture: &Fixture) -> ProfileId {
    fixture.engine.0.borrow().profiles[0].id
}

fn report(fixture: &mut Fixture, id: u32, status: DownloadStatus) {
    let report = DownloadReport {
        id: DownloadId(id),
        address: "https://example.org/a.pdf".to_owned(),
        name: "a.pdf".to_owned(),
        mime: "application/pdf".to_owned(),
        path: Some("/home/a.pdf".into()),
        received_bytes: 0,
        total_bytes: None,
        bytes_per_second: 0,
        status,
        tab: None,
    };
    let profile = first_profile(fixture);
    fixture.profile(profile, ProfileEvent::Download(report));
}

fn control(fixture: &mut Fixture, id: u32, action: &str) {
    fixture.send(&json!({"type": "controlDownload", "id": id, "action": action}));
}

/// State of every download in the last message about them.
fn states(messages: &[Value]) -> Vec<&str> {
    let mut messages = messages.iter().rev();
    let last = messages.find(|message| message["type"] == "downloadsChanged");
    let downloads = last.unwrap()["downloads"].as_array().unwrap().iter();
    downloads
        .map(|download| download["state"]["type"].as_str().unwrap())
        .collect()
}

#[test]
fn only_the_windows_of_the_profile_show_its_downloads() {
    let mut fixture = two_open_profiles();
    report(&mut fixture, 1, DownloadStatus::Running);
    assert_eq!(fixture.told("downloadsChanged"), [1]);
}

#[test]
fn the_last_window_asks_before_a_download_is_lost() {
    let mut fixture = Fixture::new();
    report(&mut fixture, 7, DownloadStatus::Paused);
    fixture.take();
    fixture.window(1, WindowEvent::CloseRequested);
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["focus window 1"]);
    let question = json!({"type": "downloadMenuRequested", "menu": "closeWithDownloads"});
    assert_eq!(messages, [question]);

    // Without its last tab, the window goes on with an empty one.
    fixture.tab(1, TabEvent::Closed);
    let calls = fixture.calls();
    assert!(!calls.contains(&"close window 1".to_owned()));
    assert!(calls.contains(&"show 2".to_owned()));

    let profile = first_profile(&fixture).0;
    fixture.send(&json!({"type": "cancelDownloadsAndClose"}));
    let expected = [
        "close popup in 1",
        &format!("Cancel 7 in {profile}"),
        "close window 1",
    ];
    assert_eq!(fixture.calls(), expected);
}

#[test]
fn a_restart_asks_about_the_downloads_of_every_profile() {
    let mut fixture = two_open_profiles();
    report(&mut fixture, 1, DownloadStatus::Running);
    fixture.take();
    fixture.send_from(2, &json!({"type": "restartToUpdate"}));
    assert_eq!(fixture.told("downloadMenuRequested"), [2]);
    assert_eq!(fixture.calls(), ["close popup in 2"]);
    fixture.send_from(2, &json!({"type": "cancelDownloadsAndRestart"}));
    let calls = fixture.calls();
    assert!(calls[1].starts_with("Cancel 1 in "));
    assert_eq!(calls.last().unwrap(), "close window 1");
}

#[test]
fn a_failed_download_continues_or_begins_again() {
    let mut fixture = Fixture::new();
    let failed = |is_resumable| DownloadStatus::Failed {
        cause: DownloadFailure::Network,
        error: "NETWORK_FAILED",
        is_resumable,
    };
    report(&mut fixture, 1, failed(true));
    control(&mut fixture, 1, "retry");
    let profile = first_profile(&fixture).0;
    assert_eq!(fixture.calls(), [format!("Resume 1 in {profile}")]);

    report(&mut fixture, 1, failed(false));
    control(&mut fixture, 1, "retry");
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["download https://example.org/a.pdf in 1"]);
    assert!(states(&messages).is_empty());
}

#[test]
fn a_file_that_is_gone_is_shown_as_missing_and_clearing_keeps_what_runs() {
    let mut fixture = Fixture::new();
    report(&mut fixture, 1, DownloadStatus::Finished);
    report(&mut fixture, 2, DownloadStatus::Running);
    control(&mut fixture, 1, "open");
    let profile = first_profile(&fixture);
    fixture.profile(profile, ProfileEvent::Woken);
    assert_eq!(states(&fixture.take().1), ["running", "missing"]);
    fixture.send(&json!({"type": "clearDownloads"}));
    assert_eq!(states(&fixture.take().1), ["running"]);
    control(&mut fixture, 2, "remove");
    assert!(fixture.take().1.is_empty());
}

#[test]
fn a_chosen_folder_applies_at_once() {
    let mut fixture = Fixture::new();
    let profile = first_profile(&fixture);
    let folder = ProfileEvent::DownloadFolder("/downloads".to_owned());
    fixture.profile(profile, folder);
    fixture.send(&json!({"type": "chooseDownloadFolder"}));
    fixture.take();
    fixture.profile(profile, ProfileEvent::Woken);
    let chosen = Some(Path::new("/downloads").join("chosen"));
    assert_eq!(fixture.calls(), [format!("downloads {chosen:?}")]);
}

#[test]
fn a_profile_is_not_protected_while_it_loses_a_download() {
    let mut fixture = Fixture::new();
    report(&mut fixture, 7, DownloadStatus::Running);
    fixture.take();
    fixture.send(&json!({"type": "protectProfile", "id": 1, "password": "long enough"}));
    let (calls, messages) = fixture.take();
    assert!(calls.is_empty(), "{calls:?}");
    assert_eq!(messages[0]["problem"], "unfinishedDownloads");
}
