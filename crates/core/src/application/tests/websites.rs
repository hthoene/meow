//! What the user learns and decides about websites.

use serde_json::{Value, json};

use super::fixture::Fixture;
use crate::{BlockedPopup, Connection, PopupId, TabChange, TabEvent, WindowEvent};

const SHOP: &str = "https://www.shop.example/";

impl Fixture {
    fn show_page(&mut self, address: &str) {
        self.visit(address);
        let change = TabChange::Address(address.to_owned());
        self.tab(1, TabEvent::Changed(change));
    }

    /// Sends a command about a website and returns the last answer of this type.
    fn ask_about(&mut self, command: &Value, answer: &str) -> Value {
        self.take();
        self.send(&json!({"type": "website", "command": command}));
        let messages = self.take().1;
        let answer = messages.iter().rfind(|message| message["type"] == answer);
        answer.cloned().unwrap_or_default()
    }

    fn decide(&mut self, domain: &str, permission: &str, decision: &str) -> Value {
        let website = json!({"before": "www.", "domain": domain});
        let command = json!({"type": "decide", "website": website, "permission": permission, "decision": decision});
        self.ask_about(&command, "website")
    }

    fn block_popup(&mut self, id: u32) {
        let popup = BlockedPopup {
            id: PopupId(id),
            address: meow_ui_protocol::PageAddress("https://pay.example/".to_owned()),
        };
        self.tab(1, TabEvent::PopupBlocked(popup));
    }
}

#[test]
fn a_website_shows_its_connection_and_what_it_may_do() {
    let mut fixture = Fixture::new();
    fixture.show_page(SHOP);
    let connection = TabChange::Connection(Some(Connection::Secure));
    fixture.tab(1, TabEvent::Changed(connection));
    let details = fixture.decide("shop.example", "clipboard", "allowed")["details"].clone();
    assert_eq!(details["website"]["domain"], "shop.example");
    assert_eq!(details["connection"], "secure");
    let permissions = json!([
        {"permission": "camera", "decision": "ask"},
        {"permission": "microphone", "decision": "ask"},
        {"permission": "location", "decision": "ask"},
        {"permission": "notifications", "decision": "ask"},
        {"permission": "popups", "decision": "blocked"},
        {"permission": "clipboard", "decision": "allowed"},
    ]);
    assert_eq!(details["permissions"], permissions);
}

#[test]
fn a_decision_never_applies_to_another_website_than_the_visible_one() {
    let mut fixture = Fixture::new();
    fixture.show_page("https://www.other.example/");
    fixture.decide("shop.example", "camera", "allowed");
    assert!(fixture.engine.0.borrow().decided.is_empty());
}

#[test]
fn a_decision_outlives_the_visit() {
    let mut fixture = Fixture::new();
    fixture.show_page(SHOP);
    fixture.request(1, SHOP);
    fixture.answer_question(true, false);
    fixture.decide("shop.example", "camera", "allowed");
    fixture.take();
    fixture.visit("https://other.example/");
    let forgotten = "forget [Microphone] of https://www.shop.example/".to_owned();
    assert!(fixture.calls().contains(&forgotten));
}

#[test]
fn a_website_can_lose_all_decisions_at_once() {
    let mut fixture = Fixture::new();
    fixture.show_page(SHOP);
    fixture.decide("shop.example", "camera", "allowed");
    fixture.decide("shop.example", "popups", "allowed");
    let listed = fixture.ask_about(&json!({"type": "list"}), "decidedWebsites");
    let website = json!({"before": "www.", "domain": "shop.example"});
    let websites = listed["websites"].as_array().unwrap();
    assert_eq!(websites.len(), 1);
    assert_eq!(websites[0]["website"], website);
    assert_eq!(websites[0]["permissions"].as_array().unwrap().len(), 2);
    fixture.send(&json!({"type": "website", "command": {"type": "reset", "website": website}}));
    let calls = fixture.calls();
    for permission in ["Camera", "Popups"] {
        assert!(calls.contains(&format!("forget [{permission}] of {SHOP}")));
    }
}

#[test]
fn a_blocked_window_opens_once_and_goes_with_its_page() {
    let mut fixture = Fixture::new();
    fixture.show_page(SHOP);
    fixture.block_popup(1);
    fixture.block_popup(2);
    let open = json!({"type": "website", "command": {"type": "openPopup", "id": 1}});
    fixture.send(&open);
    fixture.send(&open);
    let opened = "open popup 1 of 1".to_owned();
    let calls = fixture.calls();
    assert_eq!(calls.iter().filter(|call| **call == opened).count(), 1);

    let anchor = super::fixture::anchor();
    fixture.send(&json!({"type": "openMenu", "menu": "popups", "anchor": anchor}));
    fixture.window(1, WindowEvent::PopupChanged { is_open: true });
    fixture.take();
    fixture.show_page("https://www.shop.example/next");
    assert!(fixture.calls().contains(&"close popup in 1".to_owned()));
    fixture.send(&json!({"type": "website", "command": {"type": "openPopup", "id": 2}}));
    assert!(fixture.calls().is_empty());
}
