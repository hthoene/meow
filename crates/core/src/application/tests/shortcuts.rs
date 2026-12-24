//! Shortcuts that the user changes.

use serde_json::{Value, json};

use super::{
    fixture::{Fixture, combination},
    private_windows::with_private_window,
};
use crate::{EventHandler, KeyUse, WindowId};

fn change(fixture: &mut Fixture, window: u32, action: &str, keys: &str) {
    let owner = json!({"type": "browser", "action": action});
    let command = json!({"type": "assign", "owner": owner, "keys": keys});
    fixture.send_from(window, &json!({"type": "shortcuts", "command": command}));
}

fn key_use(fixture: &Fixture, window: u32, keys: &str) -> KeyUse {
    let key = combination(keys);
    fixture.browser.key_use(WindowId(window), key)
}

#[test]
fn a_change_works_at_once_in_all_windows() {
    let mut fixture = with_private_window();
    fixture.press_in(2, "Mod+N");
    fixture.take();
    change(&mut fixture, 2, "newTab", "Alt+N");
    assert_eq!(fixture.told("shortcutsChanged"), [2, 3, 4]);
    for window in [2, 3, 4] {
        assert_eq!(key_use(&fixture, window, "Alt+N"), KeyUse::Meow);
        assert_eq!(key_use(&fixture, window, "Mod+T"), KeyUse::Page);
    }
    // The first profile has its own ones.
    assert_eq!(key_use(&fixture, 1, "Mod+T"), KeyUse::Meow);
    fixture.press_in(4, "Mod+T");
    assert!(fixture.calls().is_empty());
    fixture.press_in(4, "Alt+N");
    // The empty tab of the window is enough.
    assert_eq!(fixture.calls(), ["focus interface 4"]);
}

#[test]
fn a_change_outlives_the_browser() {
    let mut fixture = Fixture::new();
    change(&mut fixture, 1, "print", "F9");
    let folder = fixture.folder.clone();
    drop(fixture);
    let mut fixture = Fixture::start(folder, &[]);
    fixture.ready(crate::ProfileId::FIRST);
    assert_eq!(key_use(&fixture, 1, "F9"), KeyUse::MeowAfterPage);
}

#[test]
fn while_the_user_chooses_one_no_shortcut_has_an_effect() {
    let mut fixture = Fixture::new();
    let record = |owner: Value| {
        let command = json!({"type": "record", "owner": owner});
        json!({"type": "shortcuts", "command": command})
    };
    fixture.send(&record(json!({"type": "browser", "action": "newTab"})));
    assert_eq!(key_use(&fixture, 1, "Mod+P"), KeyUse::Meow);
    assert_eq!(key_use(&fixture, 1, "Shift+Tab"), KeyUse::Free);
    fixture.press("Mod+P");
    let (calls, messages) = fixture.take();
    assert!(calls.is_empty());
    let by = json!({"type": "browser", "action": "print"});
    let problem = json!({"type": "taken", "by": by});
    let expected = json!({"type": "shortcutPressed", "keys": "Mod+P", "problem": problem});
    assert_eq!(messages, [expected]);
    fixture.send(&record(Value::Null));
    fixture.press("Mod+P");
    assert_eq!(fixture.calls(), ["Print for 1"]);
}
