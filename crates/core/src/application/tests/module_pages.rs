//! Pages and panels of modules.

use std::sync::{Condvar, Mutex};

use meow_module_api::{
    ApiVersion, Context, Event, Manifest, Module, ModuleEntry, Result,
    contribute::{Command, Contributions, OwnPage, Panel, PanelPlacement, ToolbarButton},
};
use serde_json::json;

use super::fixture::{Fixture, anchor};
use crate::{ProfileEvent, ProfileId, TabChange, TabEvent, WindowEvent};

/// How many messages the module below answered.
static ANSWERED: Mutex<u32> = Mutex::new(0);
static CHANGED: Condvar = Condvar::new();

/// Answers every message of its pages with the name of the page.
struct Shelf;

impl Module for Shelf {
    fn on_event(&mut self, context: &Context, event: &Event) -> Result<()> {
        if let Event::SurfaceMessage(message) = event {
            let answer = json!([message.name]).to_string();
            context.ui()?.post_message(message.surface, &answer)?;
            *ANSWERED.lock().unwrap() += 1;
            CHANGED.notify_all();
        }
        Ok(())
    }
}

fn manifest() -> Manifest {
    let panel = Panel::new("books", "Books", "books.html").placement(PanelPlacement::Popup);
    Manifest::new("shelf", "Shelf", "1.0.0", ApiVersion::CURRENT).contributes(
        Contributions::new()
            .commands([Command::new("open", "Open")])
            .toolbar([ToolbarButton::new("open").panel("books".to_owned())])
            .pages([OwnPage::new("index", "Shelf", "index.html")])
            .panels([panel]),
    )
}

const ENTRY: ModuleEntry = ModuleEntry::new(manifest, || Box::new(Shelf));

/// Waits for this answer and returns what the engine was asked for since then.
fn answer(fixture: &mut Fixture, number: u32) -> Vec<String> {
    let answered = ANSWERED.lock().unwrap();
    drop(
        CHANGED
            .wait_while(answered, |count| *count < number)
            .unwrap(),
    );
    fixture.profile(ProfileId(1), ProfileEvent::Woken);
    fixture.take().0
}

#[test]
fn pages_and_panels_talk_to_their_own_module_only() {
    let mut fixture = Fixture::with_modules(&[ENTRY]);
    fixture.send(&json!({
        "type": "pressModuleButton", "module": "shelf", "command": "open", "anchor": anchor()
    }));
    assert_eq!(fixture.take().0, ["panel meow://shelf/books.html in 1"]);
    let message = |address: &str| WindowEvent::PanelMessage {
        address: address.to_owned(),
        json: "1".to_owned(),
    };
    fixture.window(1, message("meow://other/books.html"));
    fixture.window(1, message("meow://shelf/books.html"));
    assert_eq!(
        answer(&mut fixture, 1),
        [r#"to shelf in Panel(WindowId(1)): {"message":["books"]}"#]
    );

    let address = "meow://shelf/index?a".to_owned();
    fixture.tab(1, TabEvent::Changed(TabChange::Address(address.clone())));
    let json = "2".to_owned();
    fixture.tab(1, TabEvent::ModulePageMessage { address, json });
    assert_eq!(
        answer(&mut fixture, 2),
        [r#"to shelf in Tab(TabId(1)): {"message":["index"]}"#]
    );
}
