use meow_ui_protocol::Appearance;
use serde_json::json;

use super::Fixture;
use crate::{EngineEvent, EventHandler, TabChange, TabId, browser::settings_page::SETTINGS_PAGE};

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
fn settings_open_once() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({"type": "openSettings"}));
    assert_eq!(fixture.calls(), ["open meow://settings/", "show 2"]);
    fixture.browser.handle(EngineEvent::TabChanged {
        tab: TabId(2),
        change: TabChange::Address(format!("{SETTINGS_PAGE}#privacy")),
    });
    fixture.send(&json!({"type": "openSettings"}));
    assert_eq!(fixture.calls(), ["show 2"]);
}

#[test]
fn module_settings_are_shown_translated_and_changed() {
    let mut fixture = Fixture::new();
    fixture.send(&json!({
        "type": "setModuleSetting", "module": "silent", "key": "loud", "value": false,
    }));
    let shown = |fixture: &Fixture| {
        let messages = fixture.take().1;
        let last = messages.last().unwrap();
        assert_eq!(last["type"], "modulesChanged");
        last["modules"][0]["settings"][0].clone()
    };
    let setting = shown(&fixture);
    assert_eq!(setting["title"], "Loud");
    assert_eq!(
        (&setting["value"], &setting["default"]),
        (&json!(false), &json!(true))
    );
    let stored = &fixture.browser.settings.get().modules["silent"];
    assert_eq!(stored["loud"], false.into());

    let mut appearance = serde_json::to_value(Appearance::default()).unwrap();
    appearance["language"] = "de".into();
    fixture.send(&json!({"type": "setAppearance", "appearance": appearance}));
    assert_eq!(shown(&fixture)["title"], "Laut");

    fixture.send(&json!({"type": "resetModuleSettings", "module": "silent"}));
    assert_eq!(shown(&fixture)["value"], true);
    assert!(fixture.browser.settings.get().modules.is_empty());
}
