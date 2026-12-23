//! Several profiles and windows at the same time.

use std::{fs, rc::Rc};

use meow_ui_protocol::ProfileLook;
use serde_json::{Value, json};

use super::fixture::Fixture;
use crate::{
    Arguments, EngineEvent, EventHandler, Folders, Key, PagePlace, ProfileEntry, ProfileEvent,
    ProfileId, TabChange, TabEvent, TabId, WindowEvent, WindowId, store::Store,
};

pub(super) const SECOND: ProfileId = ProfileId(2);
pub(super) const TEMPORARY: ProfileId = ProfileId(u32::MAX);

impl Fixture {
    /// A data folder that already knows two profiles.
    pub(super) fn with_two_profiles(arguments: &[&str]) -> Self {
        let folder = Rc::new(tempfile::tempdir().unwrap());
        let file = Folders::new(folder.path().to_owned()).application();
        let mut settings = Store::<crate::ApplicationSettings>::open(file);
        settings.update(|settings| {
            settings.profiles.push(ProfileEntry {
                id: SECOND,
                look: ProfileLook::default(),
            });
        });
        drop(settings);
        Self::start(folder, arguments)
    }

    pub(super) fn relaunch(&mut self, arguments: &[&str]) {
        let arguments = arguments.iter().map(|text| (*text).to_owned()).collect();
        self.browser
            .handle(EngineEvent::Relaunched(Arguments(arguments)));
    }
}

/// Window 1 with tab 1 belongs to the first profile, window 2 with tab 2 to the second one.
pub(super) fn two_open_profiles() -> Fixture {
    let mut fixture = Fixture::with_two_profiles(&[]);
    fixture.ready(ProfileId::FIRST);
    fixture.draw(1);
    fixture.relaunch(&["--profile=2"]);
    fixture.ready(SECOND);
    fixture.draw(2);
    fixture.take();
    fixture
}

#[test]
fn settings_and_module_data_of_profiles_are_separate() {
    let mut fixture = two_open_profiles();
    let privacy = json!({"blockThirdPartyCookies": false, "cookieExceptions": ["secret.example"]});
    fixture.send_from(2, &json!({"type": "setPrivacy", "privacy": privacy}));
    assert_eq!(fixture.told("privacyChanged"), [2]);
    fixture.send_from(
        2,
        &json!({
            "type": "setModuleSetting", "module": "silent", "key": "loud", "value": false,
        }),
    );
    assert_eq!(fixture.told("modulesChanged"), [2]);
    fixture.send_from(1, &json!({"type": "ready"}));
    let state = fixture.take().1[0]["state"].clone();
    assert_eq!(state["privacy"]["cookieExceptions"], json!([]));
    assert_eq!(state["modules"][0]["settings"][0]["value"], true);

    let folders = Folders::new(fixture.folder.path().to_owned());
    let (first, second) = (folders.profile(ProfileId::FIRST), folders.profile(SECOND));
    drop(fixture.browser);
    // What a locked profile must hide is nowhere else.
    let text = |file: crate::StoredFile| {
        file.read::<Value>()
            .unwrap()
            .unwrap_or_default()
            .to_string()
    };
    assert!(text(second.settings()).contains("secret.example"));
    for file in [folders.application(), first.settings()] {
        assert!(!text(file).contains("secret.example"));
    }
    let modules = second.modules().path("").unwrap();
    assert!(modules.starts_with(second.engine().unwrap().data));
    assert!(second.modules().exists("silent"));
}

#[test]
fn every_profile_learns_about_changed_connections() {
    let mut fixture = two_open_profiles();
    fixture.send_from(
        2,
        &json!({"type": "setPrivacy", "privacy": {"secureDns": "off"}}),
    );
    assert_eq!(fixture.told("privacyChanged"), [1, 2]);
    fixture.send_from(1, &json!({"type": "ready"}));
    let (_, messages) = fixture.take();
    assert_eq!(messages[0]["state"]["privacy"]["secureDns"], "off");
}

#[test]
fn a_profile_ends_with_its_last_window_and_the_others_go_on() {
    let mut fixture = two_open_profiles();
    fixture.window(
        1,
        WindowEvent::Shortcut(crate::KeyPress {
            key: Key::Character('N'),
            command: true,
            control: false,
            shift: false,
            alt: false,
            alt_graph: false,
        }),
    );
    assert_eq!(
        fixture.calls(),
        ["open window in 1", "open about:blank in 3"]
    );
    fixture.window(1, WindowEvent::Closed);
    assert!(fixture.calls().is_empty());
    fixture.window(3, WindowEvent::Closed);
    assert_eq!(fixture.calls(), ["close profile 1"]);

    fixture.send_from(2, &json!({"type": "newTab"}));
    assert_eq!(
        fixture.calls(),
        ["open about:blank in 2", "show 4", "focus interface 2"]
    );
    // A closed profile can come back.
    fixture.relaunch(&["--profile=1"]);
    fixture.ready(ProfileId::FIRST);
    assert_eq!(fixture.calls()[2], "open window in 1");
}

#[test]
fn tabs_stay_in_their_window() {
    let mut fixture = Fixture::new();
    fixture.press(Key::Character('N'));
    fixture.draw(2);
    fixture.take();
    fixture.send_from(2, &json!({"type": "newTab"}));
    assert_eq!(fixture.told("tabOpened"), [2]);
    fixture.tab(1, TabEvent::Changed(TabChange::Title("x".to_owned())));
    fixture.tab(
        1,
        TabEvent::Changed(TabChange::Address("https://example.org".to_owned())),
    );
    assert_eq!(fixture.told("tabUpdated"), [1]);
    fixture.calls();

    // Closing one of two tabs shows its neighbour, and closing the last one closes only its window.
    fixture.tab(3, TabEvent::Closed);
    assert_eq!(fixture.calls(), ["show 2"]);
    fixture.tab(2, TabEvent::Closed);
    assert_eq!(fixture.calls(), ["close window 2"]);
    fixture.window(2, WindowEvent::Closed);
    assert!(fixture.calls().is_empty());

    let new = crate::NewTab {
        id: TabId(9),
        window: WindowId(1),
        foreground: true,
        link: None,
    };
    fixture.tab(1, TabEvent::Opened(new));
    assert_eq!(fixture.told("tabOpened"), [1]);
}

#[test]
fn settings_reach_every_window_of_the_profile() {
    let mut fixture = Fixture::new();
    fixture.press(Key::Character('N'));
    fixture.take();
    fixture.send(&json!({"type": "setPrivacy", "privacy": {"preloadPages": false}}));
    assert_eq!(fixture.told("privacyChanged"), [1, 2]);
}

#[test]
fn links_from_other_programs_open_where_the_user_was_last() {
    let mut fixture = two_open_profiles();
    fixture.focus(1);
    fixture.relaunch(&["https://a.example/"]);
    assert_eq!(
        fixture.calls(),
        ["focus window 1", "open https://a.example/ in 1", "show 3"]
    );
    fixture.focus(2);
    fixture.relaunch(&[]);
    assert_eq!(fixture.calls(), ["focus window 2"]);
    // An extension without a window means its own profile.
    let request = ProfileEvent::PageRequested {
        address: "https://b.example/".to_owned(),
        place: PagePlace::Tab { foreground: false },
    };
    fixture.profile(ProfileId::FIRST, request);
    assert_eq!(fixture.calls(), ["open https://b.example/ in 1"]);

    // The next start continues with the profile that was used last.
    let folder = Rc::clone(&fixture.folder);
    drop(fixture);
    let fixture = Fixture::start(folder, &[]);
    assert_eq!(fixture.engine.0.borrow().profiles[0].id, SECOND);
}

#[test]
fn a_link_before_the_profile_is_ready_is_not_lost() {
    let folder = Rc::new(tempfile::tempdir().unwrap());
    let mut fixture = Fixture::start(folder, &[]);
    fixture.relaunch(&["https://a.example/"]);
    fixture.ready(ProfileId::FIRST);
    let calls = fixture.calls();
    assert!(calls.contains(&"open https://a.example/ in 2".to_owned()));
}

#[test]
fn a_temporary_profile_leaves_nothing_behind() {
    let mut fixture = Fixture::new();
    fixture.relaunch(&["--profile=temporary"]);
    fixture.ready(TEMPORARY);
    assert!(fixture.engine.0.borrow().profiles[1].folders.is_none());
    fixture.draw(2);
    let temporary = fixture.folder.path().join("temporary");
    let files = || fs::read_dir(&temporary).map_or(0, Iterator::count);
    // Modules create their files when they need them.
    fs::create_dir_all(temporary.join(TEMPORARY.0.to_string())).unwrap();
    assert_eq!(files(), 1);
    fixture.send_from(
        2,
        &json!({"type": "setPrivacy", "privacy": {"httpExceptions": ["x.example"]}}),
    );
    fixture.focus(2);
    fixture.window(2, WindowEvent::Closed);
    assert!(!temporary.exists());

    let folder = Rc::clone(&fixture.folder);
    drop(fixture);
    let fixture = Fixture::start(folder, &[]);
    assert_eq!(fixture.engine.0.borrow().profiles[0].id, ProfileId::FIRST);
}

#[test]
fn an_unknown_profile_is_not_created() {
    let fixture = Fixture::hidden(&["--profile=7"]);
    assert_eq!(fixture.engine.0.borrow().profiles[0].id, ProfileId::FIRST);
}
