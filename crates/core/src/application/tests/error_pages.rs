use serde_json::{Value, json};

use super::fixture::Fixture;
use crate::{NavigationStep, PageFailure, PageProblem, TabChange, TabEvent};

/// The content of the page that the engine has to show.
fn shown(fixture: &mut Fixture) -> Option<Value> {
    let calls = fixture.calls();
    let page = calls
        .iter()
        .find_map(|call| call.strip_prefix("show error in 1: "))?;
    serde_json::from_str(page).ok()
}

#[test]
fn a_page_that_fails_is_described_in_the_colours_of_the_user() {
    let mut fixture = Fixture::new();
    let address = "https://user@www.gone.example:8443/a?b".to_owned();
    fixture.tab(1, TabEvent::Changed(TabChange::Address(address)));
    let failure = PageFailure {
        problem: PageProblem::NotFound,
        code: "ERR_NAME_NOT_RESOLVED".to_owned(),
        title: String::new(),
    };
    fixture.tab(1, TabEvent::PageFailed(failure));
    let page = shown(&mut fixture).unwrap();
    assert_eq!(page["website"], "www.gone.example");
    assert_eq!(page["problem"], json!({"type": "notFound"}));

    let mut appearance = page["appearance"].clone();
    appearance["mode"] = "pitchBlack".into();
    let change = json!({"type": "setAppearance", "appearance": appearance});
    fixture.send(&change);
    let page = shown(&mut fixture).unwrap();
    assert_eq!(page["appearance"]["mode"], "pitchBlack");

    let step = NavigationStep::Committed {
        address: "https://found.example/".to_owned(),
        transition: meow_module_api::tabs::Transition::Typed,
    };
    fixture.tab(1, TabEvent::Navigation(step));
    fixture.send(&change);
    assert_eq!(shown(&mut fixture), None);
}
