//! Links that belong to other programs.

use serde_json::{Value, json};

use super::fixture::Fixture;
use crate::{NavigationStep, ProfileEvent, ProfileId, TabEvent, programs::OPENED};

const MAIL: &str = "mailto:a@b.example";

impl Fixture {
    fn ask_for(&mut self, address: &str, is_clicked: bool) -> Value {
        self.take();
        self.tab(
            1,
            TabEvent::ProgramRequested {
                address: address.to_owned(),
                page: "https://www.shop.example/contact".to_owned(),
                is_clicked,
            },
        );
        self.profile(ProfileId::FIRST, ProfileEvent::Woken);
        self.program_question()
    }

    /// What the interface shows now, or null if nothing changed.
    fn program_question(&self) -> Value {
        let updated = self.take().1;
        let updated = updated.iter().rfind(|event| event["type"] == "tabUpdated");
        let question = updated.map_or(Value::Null, |event| event["tab"]["question"].clone());
        question["topic"].clone()
    }

    fn answer_program(&mut self, open: bool) -> Vec<String> {
        let answer = if open { "accept" } else { "decline" };
        self.reply(&json!({"type": answer}));
        OPENED.take()
    }

    fn load_page(&mut self, address: &str) {
        let step = NavigationStep::Committed {
            address: address.to_owned(),
            transition: meow_module_api::tabs::Transition::Link,
        };
        self.tab(1, TabEvent::Navigation(step));
    }
}

#[test]
fn a_program_only_gets_what_the_user_allows() {
    let mut fixture = Fixture::new();
    let question = json!({"type": "program", "program": "Mail", "address": MAIL});
    assert_eq!(fixture.ask_for(MAIL, true), question);
    assert!(OPENED.take().is_empty());
    assert!(fixture.answer_program(false).is_empty());
    assert!(fixture.answer_program(true).is_empty());

    assert_eq!(fixture.ask_for(MAIL, true), question);
    assert_eq!(fixture.answer_program(true), [MAIL]);
    assert_eq!(fixture.program_question(), Value::Null);

    // Nobody can open it.
    assert_eq!(fixture.ask_for("tel:123", true)["program"], Value::Null);
    assert!(fixture.answer_program(true).is_empty());
}

#[test]
fn a_page_asks_only_once_on_its_own() {
    let mut fixture = Fixture::new();
    assert_eq!(fixture.ask_for(MAIL, false)["program"], "Mail");
    assert!(fixture.answer_program(false).is_empty());
    assert_eq!(fixture.ask_for(MAIL, false), Value::Null);
    assert_eq!(fixture.ask_for(MAIL, true)["program"], "Mail");

    // The question goes with its page.
    fixture.take();
    fixture.load_page("https://other.example/");
    assert_eq!(fixture.program_question(), Value::Null);
    assert!(fixture.answer_program(true).is_empty());
    assert_eq!(fixture.ask_for(MAIL, false)["program"], "Mail");
}

#[test]
fn an_answer_for_an_earlier_page_is_dropped() {
    let mut fixture = Fixture::new();
    let request = TabEvent::ProgramRequested {
        address: MAIL.to_owned(),
        page: String::new(),
        is_clicked: true,
    };
    fixture.tab(1, request);
    fixture.load_page("https://other.example/");
    fixture.take();
    fixture.profile(ProfileId::FIRST, ProfileEvent::Woken);
    assert_eq!(fixture.program_question(), Value::Null);
}
