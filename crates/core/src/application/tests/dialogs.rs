//! What pages and servers wait for.

use serde_json::{Value, json};

use super::fixture::{Fixture, wait};
use crate::{
    DialogId, DialogKind, DialogRequest, MessageReply, NavigationStep, PageText, TabChange,
    TabEvent,
};

const SHOP: &str = "https://www.shop.example/";

impl Fixture {
    fn show_shop(&mut self) {
        self.visit(SHOP);
        self.tab(1, TabEvent::Changed(TabChange::Address(SHOP.to_owned())));
    }

    fn open_dialog(&mut self, tab: u32, id: u64, kind: DialogKind) {
        let id = DialogId(id);
        self.tab(tab, TabEvent::DialogRequested(DialogRequest { id, kind }));
    }

    fn has_done(&self, call: &str) -> bool {
        self.calls().iter().any(|known| known == call)
    }
}

fn message(origin: &str) -> DialogKind {
    DialogKind::Message {
        origin: origin.to_owned(),
        text: PageText("a".repeat(20_000)),
        reply: MessageReply::YesOrNo,
    }
}

fn sign_in(origin: &str) -> DialogKind {
    DialogKind::SignIn {
        origin: origin.to_owned(),
        is_proxy: false,
    }
}

#[test]
fn a_message_names_its_website_and_comes_before_other_questions() {
    let mut fixture = Fixture::new();
    fixture.show_shop();
    fixture.request(1, SHOP);
    fixture.open_dialog(1, 2, message("https://chat.example/"));
    let question = fixture.question();
    assert_eq!(question["website"]["domain"], "chat.example");
    assert_eq!(question["around"]["domain"], "shop.example");
    assert_eq!(question["topic"]["text"].as_str().unwrap().len(), 10_000);
    fixture.reply(&json!({"type": "accept"}));
    assert!(fixture.has_done("dialog 2 in 1: Accept"));
    assert_eq!(fixture.question()["topic"]["type"], "permissions");
}

#[test]
fn a_dialog_never_outlives_its_page() {
    let mut fixture = Fixture::new();
    fixture.show_shop();
    fixture.open_dialog(1, 1, message(SHOP));
    fixture.tab(1, TabEvent::DialogWithdrawn(DialogId(1)));
    assert_eq!(fixture.question(), Value::Null);
    fixture.open_dialog(1, 2, message(SHOP));
    fixture.show_shop();
    assert_eq!(fixture.question(), Value::Null);
}

#[test]
fn a_login_belongs_to_its_server_and_stays_out_of_logs() {
    let mut fixture = Fixture::new();
    fixture.show_shop();
    fixture.open_dialog(1, 1, sign_in("https://files.example/"));
    assert_eq!(fixture.question()["around"]["domain"], "shop.example");
    let started = NavigationStep::Started {
        address: "https://staff.example/".to_owned(),
        is_redirect: false,
    };
    fixture.tab(1, TabEvent::DialogWithdrawn(DialogId(1)));
    fixture.tab(1, TabEvent::Navigation(started));
    fixture.open_dialog(1, 2, sign_in("https://staff.example/"));
    let question = fixture.question();
    assert_eq!(question["website"]["domain"], "staff.example");
    assert_eq!(question["around"], Value::Null);
    fixture.reply(&json!({"type": "signIn", "name": "ada", "password": "secret"}));
    let calls = fixture.calls();
    let answer = calls.iter().find(|call| call.starts_with("dialog 2 in 1"));
    let answer = answer.unwrap();
    assert!(!answer.contains("ada") && !answer.contains("secret"));
}

#[test]
fn closing_a_tab_again_leaves_its_page() {
    let mut fixture = Fixture::new();
    fixture.show_shop();
    fixture.send(&json!({"type": "newTab"}));
    fixture.send(&json!({"type": "closeTab", "id": 1}));
    fixture.take();
    fixture.open_dialog(1, 1, DialogKind::Leave { closes: true });
    assert!(fixture.has_done("show 1"));
    fixture.send(&json!({"type": "closeTab", "id": 1}));
    assert!(!fixture.has_done("dialog 1 in 1: Accept"));
    wait(500);
    fixture.send(&json!({"type": "closeTab", "id": 1}));
    assert!(fixture.has_done("dialog 1 in 1: Accept"));
}

#[test]
fn a_page_on_its_way_out_does_not_come_to_the_front() {
    let mut fixture = Fixture::new();
    fixture.show_shop();
    fixture.send(&json!({"type": "newTab"}));
    fixture.take();
    fixture.open_dialog(1, 1, DialogKind::Leave { closes: false });
    fixture.open_dialog(1, 2, message(SHOP));
    assert!(!fixture.has_done("show 1"));
}
