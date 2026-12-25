//! What pages ask the user, in a card at the address.

use std::rc::Rc;

use serde_json::{Value, json};

use super::fixture::{Fixture, wait};
use crate::{
    NavigationStep, Permission, PermissionRequest, PermissionRequestId, PermissionSite, TabEvent,
    WindowEvent,
};

const SHOP: &str = "https://www.shop.example/";

impl Fixture {
    pub(super) fn question(&mut self) -> Value {
        self.take();
        self.send(&json!({"type": "ready"}));
        let messages = self.take().1;
        messages.last().unwrap()["state"]["tabs"][0]["question"].clone()
    }

    fn show_card(&mut self) {
        let place = json!({"x": 0.0, "y": 0.0, "width": 9.0, "height": 9.0});
        let id = self.question()["id"].clone();
        self.send(&json!({"type": "showQuestion", "id": id, "place": place, "focus": false}));
        self.window(1, WindowEvent::PopupChanged { is_open: true });
    }

    fn answer_as(&mut self, id: &Value, answer: &Value) {
        self.send(&json!({"type": "answerQuestion", "id": id, "answer": answer}));
    }

    fn decide_as(&mut self, id: &Value, allow: bool, remember: bool) {
        let answer = json!({"type": "permission", "allow": allow, "remember": remember});
        self.answer_as(id, &answer);
    }

    /// Reads the question of the first tab for a while and then answers it.
    pub(super) fn answer_question(&mut self, allow: bool, remember: bool) {
        self.reply(&json!({"type": "permission", "allow": allow, "remember": remember}));
    }

    pub(super) fn reply(&mut self, answer: &Value) {
        let id = self.question()["id"].clone();
        if !id.is_null() {
            self.show_card();
            wait(500);
            self.take();
            self.answer_as(&id, answer);
        }
    }

    pub(super) fn visit(&mut self, address: &str) {
        self.visit_in(1, address);
    }

    pub(super) fn visit_in(&mut self, tab: u32, address: &str) {
        let step = NavigationStep::Committed {
            address: address.to_owned(),
            transition: meow_module_api::tabs::Transition::Link,
        };
        self.tab(tab, TabEvent::Navigation(step));
    }

    pub(super) fn request(&mut self, id: u64, origin: &str) {
        let request = PermissionRequest {
            id: PermissionRequestId(id),
            site: PermissionSite {
                origin: origin.to_owned(),
                page: SHOP.to_owned(),
            },
            permissions: vec![Permission::Camera, Permission::Microphone],
            is_kept: true,
        };
        self.tab(1, TabEvent::PermissionRequested(request));
    }
}

#[test]
fn a_question_names_who_asks_and_where() {
    let mut fixture = Fixture::new();
    fixture.visit(SHOP);
    fixture.request(1, SHOP);
    let question = fixture.question();
    assert_eq!(
        question["website"],
        json!({"before": "www.", "domain": "shop.example"})
    );
    assert_eq!(question["around"], Value::Null);
    let topic = json!({
        "type": "permissions",
        "permissions": ["camera", "microphone"],
        "canRemember": true,
    });
    assert_eq!(question["topic"], topic);
    fixture.answer_question(false, true);

    fixture.request(2, "https://chat.example");
    let question = fixture.question();
    assert_eq!(question["website"]["domain"], "chat.example");
    assert_eq!(question["around"]["domain"], "shop.example");
}

#[test]
fn nothing_is_allowed_that_the_user_cannot_have_read() {
    let mut fixture = Fixture::new();
    fixture.visit(SHOP);
    fixture.request(1, SHOP);
    let first = fixture.question()["id"].clone();
    fixture.decide_as(&first, true, true);
    fixture.show_card();
    wait(499);
    fixture.decide_as(&first, true, true);
    assert!(
        !fixture
            .calls()
            .contains(&"permission 1 in 1: true".to_owned())
    );

    // The next one replaces it at once, for example after the page withdrew it.
    fixture.request(2, SHOP);
    fixture.tab(1, TabEvent::PermissionWithdrawn(PermissionRequestId(1)));
    wait(500);
    assert_eq!(fixture.calls(), ["close popup in 1"]);
    fixture.decide_as(&first, true, true);
    assert!(fixture.calls().is_empty());
    fixture.answer_question(true, true);
    assert_eq!(
        fixture.calls(),
        ["close popup in 1", "permission 2 in 1: true"]
    );
}

#[test]
fn a_question_never_outlives_its_website() {
    let mut fixture = Fixture::new();
    fixture.visit(SHOP);
    fixture.request(1, SHOP);
    let id = fixture.question()["id"].clone();
    fixture.show_card();
    wait(500);
    fixture.visit("https://other.example/");
    assert!(fixture.calls().contains(&"close popup in 1".to_owned()));
    assert_eq!(fixture.question(), Value::Null);
    fixture.decide_as(&id, true, true);
    assert!(fixture.calls().is_empty());
}

#[test]
fn a_permission_for_a_visit_ends_with_it() {
    let mut fixture = Fixture::new();
    let forgotten = "forget [Camera, Microphone] of https://www.shop.example/".to_owned();
    fixture.visit(SHOP);
    fixture.request(1, SHOP);
    fixture.answer_question(true, false);
    assert!(
        fixture
            .calls()
            .contains(&"permission 1 in 1: true".to_owned())
    );
    fixture.visit("https://www.shop.example/next");
    assert!(!fixture.calls().contains(&forgotten));
    fixture.visit("https://other.example/");
    assert!(fixture.calls().contains(&forgotten));

    fixture.visit(SHOP);
    fixture.request(2, SHOP);
    fixture.answer_question(true, true);
    fixture.visit("https://other.example/");
    assert!(!fixture.calls().contains(&forgotten));
}

#[test]
fn a_visit_that_was_cut_short_ends_with_the_next_start() {
    let mut fixture = Fixture::new();
    fixture.visit(SHOP);
    fixture.request(1, SHOP);
    fixture.answer_question(true, false);
    let folder = Rc::clone(&fixture.folder);
    drop(fixture);

    let mut fixture = Fixture::start(folder, &[]);
    let profile = fixture.engine.0.borrow().profiles[0].id;
    fixture.ready(profile);
    let calls = fixture.calls();
    let position = |start: &str| calls.iter().position(|call| call.starts_with(start));
    assert!(position("forget [Camera, Microphone]").unwrap() < position("open window").unwrap());
}
