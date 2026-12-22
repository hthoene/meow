use meow_ui_protocol::{ExtensionAccess, ExtensionId};
use serde_json::{Value, json};

use super::fixture::Fixture;
use crate::{Extension, ExtensionSource, ExtensionStatus, ProfileEvent, ProfileId};

fn extension(id: &str, is_enabled: bool, is_confirmed: bool) -> Extension {
    Extension {
        id: ExtensionId(id.to_owned()),
        name: id.to_owned(),
        title: Some(id.to_owned()),
        icon: None,
        access: ExtensionAccess::default(),
        status: ExtensionStatus {
            is_enabled,
            source: ExtensionSource::Program { is_confirmed },
        },
    }
}

impl Fixture {
    fn find(&mut self, extensions: Vec<Extension>) {
        let event = ProfileEvent::ExtensionsChanged(extensions);
        self.profile(ProfileId::FIRST, event);
    }

    fn set_enabled(&mut self, id: &str, enabled: bool) {
        self.send(&json!({"type": "setExtensionEnabled", "id": id, "enabled": enabled}));
    }

    fn questions(&self) -> Vec<String> {
        let all = self.browser.profiles[0].external_extensions().into_iter();
        all.filter(|extension| extension.is_question)
            .map(|extension| extension.id.0)
            .collect()
    }
}

#[test]
fn each_extension_from_another_program_is_a_question_until_the_user_decides() {
    let mut fixture = Fixture::new();
    fixture.find(vec![
        extension("a", false, false),
        extension("b", false, false),
    ]);
    let (calls, messages) = fixture.take();
    assert!(calls.is_empty());
    assert_eq!(
        messages[0],
        json!({"type": "extensionsChanged", "extensions": []})
    );
    assert_eq!(fixture.questions(), ["a", "b"]);

    fixture.set_enabled("a", true);
    fixture.set_enabled("b", false);
    assert_eq!(fixture.calls(), ["enable a true"]);
    assert!(fixture.questions().is_empty());

    fixture.find(vec![
        extension("a", true, false),
        extension("b", false, false),
    ]);
    let (calls, messages) = fixture.take();
    assert!(calls.is_empty());
    assert_eq!(messages[0]["extensions"][0]["id"], "a");
    assert_eq!(messages[0]["extensions"].as_array().map(Vec::len), Some(1));
    assert!(fixture.questions().is_empty());

    fixture.set_enabled("b", true);
    assert_eq!(fixture.calls(), ["enable b true"]);
}

#[test]
fn an_extension_that_the_engine_switched_on_is_switched_off_once() {
    let mut fixture = Fixture::new();
    for _ in 0..2 {
        fixture.find(vec![extension("a", true, false)]);
    }
    let (calls, messages) = fixture.take();
    assert_eq!(calls, ["enable a false"]);
    assert_eq!(messages[0]["extensions"], json!([]));
    fixture.find(vec![extension("a", false, false)]);
    fixture.set_enabled("a", false);
    assert!(fixture.calls().is_empty());

    // Another program may add it again after the answer.
    fixture.find(vec![extension("a", true, false)]);
    assert_eq!(fixture.calls(), ["enable a false"]);
    assert_eq!(fixture.questions(), ["a"]);
}

#[test]
fn an_answer_counts_while_the_extension_is_still_being_switched_off() {
    let mut fixture = Fixture::new();
    fixture.find(vec![extension("a", true, false)]);
    fixture.set_enabled("a", true);
    assert_eq!(fixture.calls(), ["enable a false", "enable a true"]);
}

#[test]
fn an_extension_that_the_user_already_switched_on_stays_on() {
    let mut fixture = Fixture::new();
    fixture.find(vec![extension("a", true, true)]);
    let (calls, messages) = fixture.take();
    assert!(calls.is_empty());
    assert_eq!(messages[0]["extensions"][0]["id"], "a");
    assert!(fixture.questions().is_empty());
}

#[test]
fn without_questions_extensions_stay_off_silently() {
    let mut fixture = Fixture::new();
    let settings = json!({"askAboutExternal": false});
    fixture.send(&json!({"type": "setExtensionSettings", "settings": settings}));
    fixture.find(vec![extension("a", true, false)]);
    assert_eq!(fixture.calls(), ["enable a false"]);
    assert!(fixture.questions().is_empty());
}

#[test]
fn a_failure_is_shown_until_the_next_try() {
    let mut fixture = Fixture::new();
    fixture.find(vec![extension("a", false, false)]);
    let failed =
        |fixture: &Fixture| fixture.browser.profiles[0].external_extensions()[0].has_failed;
    fixture.set_enabled("a", true);
    let id = ExtensionId("a".to_owned());
    fixture.profile(ProfileId::FIRST, ProfileEvent::ExtensionChangeFailed(id));
    assert!(failed(&fixture));
    fixture.set_enabled("a", true);
    assert!(!failed(&fixture));
    assert_eq!(fixture.calls(), ["enable a true", "enable a true"]);
}

#[test]
fn only_extensions_from_other_programs_can_be_changed() {
    let mut fixture = Fixture::new();
    let mut own = extension("own", true, false);
    own.status.source = ExtensionSource::User;
    fixture.find(vec![own]);
    fixture.set_enabled("own", false);
    let remove = |id: &str| -> Value { json!({"type": "removeExtension", "id": id}) };
    fixture.send(&remove("own"));
    fixture.send(&remove("unknown"));
    assert!(fixture.calls().is_empty());

    fixture.find(vec![extension("a", false, false)]);
    fixture.send(&remove("a"));
    assert_eq!(fixture.calls(), ["remove a"]);
    assert!(fixture.questions().is_empty());
}
