//! Meow as the browser for links from other programs.

use std::rc::Rc;

use serde_json::json;

use super::fixture::Fixture;

const CHECK: &str = "checkDefaultBrowser";
const BECOME: &str = "becomeDefaultBrowser";

fn answers(fixture: &mut Fixture, command: &str) -> Vec<String> {
    fixture.take();
    fixture.send(&json!({ "type": command }));
    fixture.browser.wait_for_background();
    let messages = fixture.take().1.into_iter();
    let answers = messages.filter(|message| message["type"] == "defaultBrowserChanged");
    answers
        .map(|message| message["browser"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_interface_learns_which_browser_opens_links() {
    let mut fixture = Fixture::new();
    assert_eq!(answers(&mut fixture, CHECK), ["another"]);
    assert_eq!(answers(&mut fixture, BECOME), ["meow"]);
}

#[test]
fn a_private_window_does_not_change_the_default_browser() {
    let folder = Rc::new(tempfile::tempdir().unwrap());
    let mut fixture = Fixture::start(folder, &["--profile=temporary"]);
    let profile = fixture.engine.0.borrow().profiles[0].id;
    fixture.ready(profile);
    fixture.draw(1);
    assert!(answers(&mut fixture, BECOME).is_empty());
}
