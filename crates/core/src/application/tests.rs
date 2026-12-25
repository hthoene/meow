mod accounts;
mod add_ons;
mod apps;
mod bookmarks;
mod buttons;
mod default_browser;
mod dialogs;
mod downloads;
mod error_pages;
mod external_extensions;
mod fake_accounts;
mod fake_engine;
mod find_bar;
mod fixture;
mod groups;
mod history;
mod import;
mod main_menu;
mod managing;
mod module_commands;
mod module_pages;
mod open_tabs;
mod page_state;
mod page_steps;
mod passwords;
mod pinned_tabs;
mod private_windows;
mod profiles;
mod programs;
mod questions;
mod recovery;
mod sessions;
mod shortcuts;
mod suggestions;
mod tidying;
mod transfer;
mod updates;
mod warnings;
mod websites;

use meow_ui_protocol::Appearance;
use serde_json::{Value, json};

use self::fixture::Fixture;
use crate::{
    Arguments, EngineEvent, NewTab, PagePlace, ProfileEvent, ProfileId, TabChange, TabEvent, TabId,
    WindowEvent, WindowId,
};

#[test]
fn the_window_appears_when_the_interface_is_drawn() {
    let mut fixture = Fixture::hidden(&[]);
    assert_eq!(
        fixture.calls(),
        [
            "connections",
            "cookies true",
            "downloads None",
            "open window in 1",
            "open about:blank in 1"
        ]
    );
    fixture.send(&json!({"type": "ready"}));
    let (calls, messages) = fixture.take();
    assert!(calls.is_empty());
    assert_eq!(messages[0]["type"], "snapshot");
    assert_eq!(messages[0]["state"]["activeTab"], 1);

    fixture.send(&json!({"type": "resized", "height": 80}));
    assert_eq!(
        fixture.calls(),
        ["top 80", "show window 1", "show 1", "focus interface 1"]
    );
    fixture.send(&json!({"type": "resized", "height": 60}));
    assert_eq!(fixture.calls(), ["top 60"]);
}

#[test]
fn only_the_first_tab_exists_before_the_window_is_shown() {
    let mut fixture = Fixture::hidden(&["https://a.example/", "https://b.example/"]);
    assert_eq!(fixture.calls()[4..], ["open https://a.example/ in 1"]);
    fixture.send(&json!({"type": "resized", "height": 80}));
    let calls = fixture.calls();
    let position = |call: &str| calls.iter().position(|known| known == call);
    let shown = position("show window 1").unwrap();
    assert!(position("open https://b.example/ in 1").is_some_and(|opened| opened > shown));
    assert_eq!(position("show 2"), None);
}

#[test]
fn a_window_that_closes_before_it_is_shown_opens_no_other_tab() {
    for addresses in [&[][..], &["https://a.example/", "https://b.example/"]] {
        let mut fixture = Fixture::hidden(addresses);
        fixture.send(&json!({"type": "closeWindow"}));
        fixture.tab(1, TabEvent::Closed);
        fixture.take();
        fixture.draw(1);
        assert_eq!(fixture.calls(), ["top 80"]);
    }
}

#[test]
fn typing_an_address_loads_it_in_that_tab() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "navigate", "id": 1, "input": "example.org"}));
    assert_eq!(fixture.calls(), ["navigate 1 http://example.org"]);
}

#[test]
fn changed_privacy_reaches_the_engine_and_the_interface() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({
        "type": "setPrivacy",
        "privacy": {"blockThirdPartyCookies": false, "https": "off"},
    }));
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["cookies false"]);
    assert_eq!(messages[0]["type"], "privacyChanged");
    assert_eq!(messages[0]["privacy"]["hideLocalAddresses"], true);

    fixture.send(&json!({"type": "navigate", "id": 1, "input": "example.org"}));
    assert_eq!(fixture.calls(), ["navigate 1 https://example.org"]);
}

#[test]
fn a_tab_closes_only_after_its_page_agreed() {
    let mut fixture = Fixture::new();
    fixture.press("Mod+T");
    fixture.take();
    fixture.press("Mod+W");
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["close 2"]);
    assert!(messages.is_empty());

    fixture.tab(2, TabEvent::Closed);
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["show 1"]);
    assert_eq!(messages[0], json!({"type": "tabClosed", "id": 2}));
    assert_eq!(
        messages[1],
        json!({"type": "tabActivated", "id": 1, "at": 1_000_000_000})
    );
}

#[test]
fn closing_the_last_tab_closes_the_window() {
    let mut fixture = Fixture::new();
    fixture.tab(1, TabEvent::Closed);
    assert_eq!(fixture.calls(), ["close window 1"]);
}

#[test]
fn the_window_can_outlive_its_last_tab() {
    let mut fixture = Fixture::new();
    fixture.browser.profiles[0].keep_window_without_tabs();
    fixture.tab(1, TabEvent::Closed);
    assert_eq!(
        fixture.calls(),
        ["open about:blank in 1", "show 2", "focus interface 1"]
    );
    fixture.send(&json!({"type": "closeWindow"}));
    fixture.tab(2, TabEvent::Closed);
    assert_eq!(fixture.calls(), ["close window 1", "close window 1"]);
}

#[test]
fn a_tab_opened_by_a_page_in_the_background_stays_there() {
    let mut fixture = Fixture::new();
    let tab = NewTab {
        id: TabId(7),
        window: WindowId(1),
        foreground: false,
        link: None,
    };
    fixture.tab(1, TabEvent::Opened(tab));
    let (calls, messages) = fixture.take();
    assert!(calls.is_empty());
    assert_eq!(messages[0]["index"], 1);
    assert_eq!(messages.len(), 1);
}

#[test]
fn every_move_is_answered_with_the_place_of_the_tab() {
    let mut fixture = Fixture::new();
    fixture.press("Mod+T");
    fixture.press("Mod+T");
    fixture.take();
    let mut answer = |before: Option<u32>| {
        fixture.send(&json!({"type": "moveTab", "id": 3, "before": before}));
        fixture.take()
    };
    let moved = |index: u32| vec![json!({"type": "tabMoved", "id": 3, "index": index})];
    assert_eq!(answer(Some(1)), (vec![], moved(0)));
    assert_eq!(answer(None), (vec![], moved(2)));
    // The neighbour may have closed while the message was on its way.
    assert_eq!(answer(Some(9)), (vec![], moved(2)));
}

#[test]
fn an_extension_opens_a_real_tab() {
    let mut fixture = Fixture::new();
    let request = ProfileEvent::PageRequested {
        address: "https://example.org".to_owned(),
        place: PagePlace::Tab { foreground: true },
    };
    fixture.profile(ProfileId::FIRST, request);
    assert_eq!(fixture.calls(), ["open https://example.org in 1", "show 2"]);
}

#[test]
fn only_real_changes_reach_the_interface() {
    let mut fixture = Fixture::new();
    for _ in 0..2 {
        let address = "https://example.org/".to_owned();
        fixture.tab(1, TabEvent::Changed(TabChange::Address(address)));
    }
    let (_, messages) = fixture.take();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0]["tab"]["url"], "https://example.org/");
}

#[test]
fn settings_open_once() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "openSettings"}));
    assert_eq!(
        fixture.calls(),
        ["close popup in 1", "open meow://settings/ in 1", "show 2"]
    );
    let address = "meow://settings/#privacy".to_owned();
    fixture.tab(2, TabEvent::Changed(TabChange::Address(address)));
    fixture.send(&json!({"type": "openSettings"}));
    assert_eq!(fixture.calls(), ["close popup in 1", "show 2"]);
}

#[test]
fn the_icon_stays_within_a_site_only() {
    let mut fixture = Fixture::new();
    let mut icon_after = |change| {
        fixture.tab(1, TabEvent::Changed(change));
        fixture.take().1[0]["tab"]["icon"].clone()
    };
    icon_after(TabChange::Address("https://example.org/".to_owned()));
    icon_after(TabChange::Icon(Some("data:icon".to_owned())));
    let same_site = icon_after(TabChange::Address("https://example.org/other".to_owned()));
    assert_eq!(same_site, "data:icon");
    let other_site = icon_after(TabChange::Address("https://example.com/".to_owned()));
    assert!(other_site.is_null());
}

#[test]
fn an_unknown_message_is_ignored() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "selfDestruct"}));
    assert!(fixture.calls().is_empty());
}

#[test]
fn events_do_not_reveal_addresses_in_logs() {
    let secret = || "https://secret.example".to_owned();
    let (window, tab, profile) = (WindowId(1), TabId(1), ProfileId::FIRST);
    let request = ProfileEvent::PageRequested {
        address: secret(),
        place: PagePlace::Tab { foreground: true },
    };
    for event in [
        EngineEvent::Window {
            window,
            event: WindowEvent::InterfaceMessage(secret()),
        },
        EngineEvent::Tab {
            tab,
            event: TabEvent::Changed(TabChange::Address(secret())),
        },
        EngineEvent::Profile {
            profile,
            event: request,
        },
        EngineEvent::Relaunched(Arguments(vec![secret()])),
    ] {
        assert!(!format!("{event:?}").contains("secret"));
    }
}

#[test]
fn module_settings_are_shown_translated_and_changed() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({
        "type": "setModuleSetting", "module": "silent", "key": "loud", "value": false,
    }));
    let shown = |fixture: &Fixture| {
        let messages = fixture.take().1;
        let is_wanted = |message: &&Value| message["type"] == "modulesChanged";
        let last = messages.iter().rfind(is_wanted).unwrap();
        last["modules"][0]["settings"][0].clone()
    };
    let setting = shown(&fixture);
    assert_eq!(setting["title"], "Loud");
    assert_eq!(
        (&setting["value"], &setting["default"]),
        (&json!(false), &json!(true))
    );

    let mut appearance = serde_json::to_value(Appearance::default()).unwrap();
    appearance["language"] = "de".into();
    fixture.send(&json!({"type": "setAppearance", "appearance": appearance}));
    assert_eq!(shown(&fixture)["title"], "Laut");

    fixture.send(&json!({"type": "resetModuleSettings", "module": "silent"}));
    assert_eq!(shown(&fixture)["value"], true);
}
