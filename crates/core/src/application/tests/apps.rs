//! Websites as programs of their own.

use std::{fs, rc::Rc};

use meow_module_api::network::{FetchId, FetchResponse, FetchResult};
use serde_json::{Value, json};

use super::fixture::{Fixture, PASSWORD, anchor};
use crate::{
    AppIcon, AppIcons, Area, EventHandler, NewTab, PagePlace, ProfileEvent, ProfileId, TabChange,
    TabEvent, TabId, WindowEvent, WindowId, WindowPlace,
};

const START: &str = "https://www.railguide.example/start";

impl Fixture {
    fn offer(&mut self, tab: u32, request: u64) {
        let event = TabEvent::ManifestFound {
            page: START.to_owned(),
            manifest: "https://cdn.example/app.json".to_owned(),
        };
        self.tab(tab, TabEvent::Changed(TabChange::Address(START.to_owned())));
        self.tab(tab, event);
        let manifest = json!({
            "name": "Railguide",
            "start_url": START,
            "display": "standalone",
            "icons": [{"src": "icon.png", "sizes": "192x192"}],
        });
        let answer = FetchResponse::new(200_u16).body(manifest.to_string().into_bytes());
        let result = FetchResult::new(FetchId::from_raw((1 << 63) + request), Ok(answer));
        self.profile(ProfileId::FIRST, ProfileEvent::FetchFinished(result));
    }

    fn app_command(&mut self, window: u32, command: &Value) {
        self.send_from(window, &json!({"type": "apps", "command": command}));
    }

    /// The website is in tab 1, and its app gets window 2 with tab 2.
    fn with_app() -> (Self, String) {
        let mut fixture = Self::new();
        fixture.offer(1, 1);
        fixture.take();
        let menu = json!({"type": "openMenu", "menu": "installApp", "anchor": anchor()});
        fixture.send(&menu);
        fixture.app_command(1, &json!({"type": "describeOffer"}));
        let (calls, messages) = fixture.take();
        let icon = "load icon https://cdn.example/icon.png in 1";
        assert!(calls.contains(&icon.to_owned()), "{calls:?}");
        assert_eq!(messages[0]["offer"]["website"]["before"], "www.");
        let icons = AppIcons {
            shown: Some("data:a".to_owned()),
            sizes: vec![AppIcon {
                width_pixels: 192,
                height_pixels: 192,
                png: vec![1],
            }],
        };
        fixture.tab(1, TabEvent::AppIcons(icons));
        fixture.app_command(1, &json!({"type": "install"}));
        let opened = format!("open app Railguide for {START}");
        let (calls, _) = fixture.take();
        assert!(calls.contains(&opened), "{calls:?}");
        fixture.draw(2);
        fixture.browser.profiles[0].wait_for_entries();
        fixture.app_command(1, &json!({"type": "list"}));
        let (_, messages) = fixture.take();
        let apps = messages.last().unwrap()["apps"].as_array().unwrap().clone();
        assert_eq!((apps.len(), &apps[0]["icon"]), (1, &json!("data:a")));
        let id = apps[0]["id"].as_str().unwrap().to_owned();
        (fixture, id)
    }

    fn entry(&self, id: &str) -> Option<String> {
        let folder = self.folder.path().join("apps/profile-1").join(id);
        fs::read_to_string(folder.join("title")).ok()
    }

    fn click(&mut self, address: &str) {
        let place = PagePlace::Tab { foreground: true };
        let address = address.to_owned();
        self.window(
            2,
            WindowEvent::PageRequested {
                address,
                place,
                source: None,
            },
        );
    }

    /// The user closes the first window, whose only tab is the first one.
    fn close_first(&mut self) {
        self.close(1, &[1]);
        self.take();
    }
}

fn arguments(id: &str) -> [String; 2] {
    ["--profile=1".to_owned(), format!("--open-app={id}")]
}

#[test]
fn a_website_becomes_an_app_until_the_user_removes_it() {
    let (mut fixture, id) = Fixture::with_app();
    assert_eq!(fixture.entry(&id).as_deref(), Some("Railguide"));
    fixture.send(&json!({"type": "ready"}));
    let state = fixture.take().1[0]["state"].take();
    assert_eq!(
        (&state["app"], &state["tabs"][0]["installable"]),
        (&Value::Null, &json!(false))
    );
    fixture.send_from(2, &json!({"type": "ready"}));
    let state = fixture.take().1[0]["state"].take();
    assert_eq!(state["app"]["name"], "Railguide");
    assert_eq!(state["tabs"].as_array().unwrap().len(), 1);

    fixture.app_command(1, &json!({"type": "open", "id": id}));
    assert_eq!(fixture.calls(), ["focus window 2"]);
    fixture.app_command(1, &json!({"type": "remove", "id": id}));
    fixture.browser.profiles[0].wait_for_entries();
    assert_eq!(fixture.entry(&id), None);
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["close window 2"]);
    let updated = messages
        .iter()
        .find(|message| message["type"] == "tabUpdated");
    assert_eq!(updated.unwrap()["tab"]["installable"], true);
}

#[test]
fn only_what_the_user_saw_is_installed() {
    let mut fixture = Fixture::new();
    fixture.offer(1, 1);
    fixture.take();
    fixture.app_command(1, &json!({"type": "install"}));
    assert_eq!(fixture.calls(), [""; 0]);
    // Another website has nothing to offer.
    let other = TabChange::Address("https://other.example/".to_owned());
    fixture.tab(1, TabEvent::Changed(other));
    let last = fixture.take().1.pop().unwrap();
    assert_eq!(last["tab"]["installable"], false);
}

#[test]
fn private_windows_offer_nothing() {
    let mut fixture = Fixture::start(
        Rc::new(tempfile::tempdir().unwrap()),
        &["--profile=temporary"],
    );
    let profile = fixture.engine.0.borrow().profiles[0].id;
    fixture.ready(profile);
    fixture.draw(1);
    fixture.take();
    fixture.tab(1, TabEvent::Changed(TabChange::Address(START.to_owned())));
    let event = TabEvent::ManifestFound {
        page: START.to_owned(),
        manifest: START.to_owned(),
    };
    fixture.tab(1, event);
    assert_eq!(fixture.calls(), [""; 0]);
}

#[test]
fn an_app_starts_without_the_other_windows_which_return_later() {
    let (mut fixture, id) = Fixture::with_app();
    fixture.open(1, "https://a.example/");
    let area = Area {
        x: 7,
        y: 0,
        width: 900,
        height: 700,
    };
    let place = WindowPlace {
        area,
        ..WindowPlace::default()
    };
    fixture.window(2, WindowEvent::Placed(place));
    fixture.close(2, &[2]);
    fixture.close(1, &[1, 3]);

    let [profile, app] = arguments(&id);
    let mut fixture = fixture.restart(&[&profile, &app]);
    fixture.ready(ProfileId::FIRST);
    let opened = format!("open app Railguide for {START}");
    let calls = fixture.calls();
    let windows = calls
        .iter()
        .filter(|call| call.starts_with("open app") || call.starts_with("open window"));
    assert_eq!(windows.collect::<Vec<_>>(), [&opened]);
    fixture.draw(1);
    fixture.take();
    fixture.relaunch(&[&profile, &app]);
    assert_eq!(fixture.calls(), ["focus window 1"]);

    // The first window with tabs brings back the last time.
    fixture.relaunch(&[]);
    fixture.draw(2);
    assert_eq!(fixture.bar(2), ["(www.railguidestart)", "a*"]);
}

#[test]
fn the_next_start_restores_entries_of_installed_apps_only() {
    let (mut fixture, id) = Fixture::with_app();
    let folder = fixture.folder.path().join("apps/profile-1").join(&id);
    fs::remove_file(folder.join("title")).unwrap();
    fixture.close(2, &[2]);
    fixture.close(1, &[1]);
    let mut fixture = fixture.restart(&[]);
    fixture.ready(ProfileId::FIRST);
    fixture.browser.profiles[0].wait_for_entries();
    assert_eq!(fixture.entry(&id).as_deref(), Some("Railguide"));

    fixture.draw(1);
    fixture.app_command(1, &json!({"type": "remove", "id": id}));
    fixture.close(1, &[1]);
    let mut fixture = fixture.restart(&[]);
    fixture.ready(ProfileId::FIRST);
    fixture.browser.profiles[0].wait_for_entries();
    assert_eq!(fixture.entry(&id), None);
}

#[test]
fn an_app_that_is_gone_leads_to_a_window_with_tabs() {
    let folder = Rc::new(tempfile::tempdir().unwrap());
    let [profile, app] = arguments("0123456789abcdef");
    let mut fixture = Fixture::start(folder, &[&profile, &app]);
    fixture.ready(ProfileId::FIRST);
    assert!(fixture.calls().contains(&"open window in 1".to_owned()));
}

#[test]
fn whatever_leads_away_from_an_app_opens_in_a_window_with_tabs() {
    let (mut fixture, _) = Fixture::with_app();
    fixture.click("https://a.example/");
    let calls = fixture.calls();
    assert_eq!(
        calls[..2],
        ["focus window 1", "open https://a.example/ in 1"]
    );
    assert_eq!(fixture.browser.window_for_tabs(TabId(2)), Some(WindowId(1)));
    fixture.app_command(2, &json!({"type": "openPageInTab"}));
    assert!(fixture.calls().contains(&format!("open {START} in 1")));
    fixture.close(1, &[1, 3, 4]);
    fixture.take();

    // A page can open a tab, which needs its window at once.
    let window = fixture.browser.window_for_tabs(TabId(2)).unwrap();
    assert_eq!(window, WindowId(3));
    let new = NewTab {
        id: TabId(20),
        window,
        foreground: true,
        link: None,
    };
    fixture.tab(2, TabEvent::Opened(new));
    fixture.draw(3);
    assert!(fixture.calls().contains(&"show 20".to_owned()));
    assert_eq!(fixture.bar(3).len(), 4);
}

#[test]
fn an_app_goes_on_after_the_last_window_with_tabs() {
    let (mut fixture, _) = Fixture::with_app();
    fixture.close_first();
    fixture.press_in(2, "Mod+T");
    assert_eq!(fixture.calls(), [""; 0]);
    fixture.press_in(2, "Mod+N");
    let calls = fixture.calls();
    assert!(
        calls
            .iter()
            .any(|call| call.starts_with("open window in 1")),
        "{calls:?}"
    );
    fixture.draw(3);
    assert_eq!(fixture.bar(3).len(), 1);
    fixture.close(3, &[3]);
    fixture.take();
    // Its window closes with its page.
    fixture.tab(2, TabEvent::Closed);
    assert_eq!(fixture.calls(), ["close window 2"]);
    fixture.window(2, WindowEvent::Closed);
    assert_eq!(fixture.calls(), ["close profile 1"]);
}

#[test]
fn a_deleted_profile_takes_its_apps_along() {
    let (mut fixture, _) = Fixture::with_app();
    let look = json!({"name": "Two"});
    fixture.send(&json!({"type": "createProfile", "look": look, "password": null}));
    fixture.send(&json!({"type": "deleteProfile", "id": 1}));
    for (window, tab) in [(2, 2), (1, 1)] {
        fixture.close(window, &[tab]);
    }
    let folder = Rc::clone(&fixture.folder);
    // The removal ends with Meow.
    drop(fixture.browser);
    assert!(!folder.path().join("apps/profile-1").exists());
}

#[test]
fn an_app_of_a_locked_profile_waits_for_the_password() {
    let (fixture, id) = Fixture::with_app();
    let mut fixture = fixture.restart(&["--protect-profile=1"]);
    fixture.browser.wait_for_background();
    let [profile, app] = arguments(&id);
    let mut fixture = fixture.restart(&[&profile, &app]);
    let chooser = fixture.engine.0.borrow().profiles[0].id;
    fixture.ready(chooser);
    assert_eq!(fixture.calls().last().unwrap(), "ask for a profile");
    fixture.draw(1);
    fixture.send(&json!({"type": "unlockProfile", "id": 1, "password": PASSWORD}));
    fixture.browser.wait_for_background();
    fixture.ready(ProfileId::FIRST);
    let calls = fixture.calls();
    assert!(
        calls.contains(&format!("open app Railguide for {START}")),
        "{calls:?}"
    );
}

#[test]
fn no_tab_moves_into_the_window_of_an_app() {
    let (mut fixture, _) = Fixture::with_app();
    fixture.send(&json!({"type": "newTab"}));
    fixture.take();
    let topic = json!({"type": "tab", "id": 1});
    fixture.send(&json!({"type": "openTabMenu", "topic": topic, "anchor": anchor()}));
    fixture.send(&json!({"type": "describeTabMenu", "topic": null}));
    let menu = &fixture.messages("tabMenu")[0]["menu"]["content"];
    assert_eq!(menu["transfer"], json!("newWindow"));
    let bar = json!({"type": "describeTabMenu", "topic": {"type": "bar"}});
    fixture.send(&bar);
    let menu = &fixture.messages("tabMenu")[0]["menu"]["content"];
    assert_eq!(menu["otherWindows"], json!(0));
    fixture.take();
    let transfer = |command: Value| json!({"type": "transfer", "command": command});
    fixture.send(&transfer(json!({"type": "move", "id": 1, "window": 2})));
    let pointer = json!({"x": 2000, "y": 20});
    let drag = json!({"type": "drag", "id": 1, "pointer": pointer, "width": 200, "height": 32});
    fixture.send(&transfer(drag));
    let (calls, messages) = fixture.take();
    assert!(
        !calls.iter().any(|call| call.starts_with("move")),
        "{calls:?}"
    );
    let told = |message: &Value| message["type"] == "tabIncoming";
    assert!(!messages.iter().any(told), "{messages:?}");
}
