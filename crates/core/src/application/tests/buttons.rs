//! Buttons of modules in the toolbar.

use std::sync::{Condvar, Mutex};

use meow_module_api::{
    ApiVersion, Context, Event, Manifest, Module, ModuleEntry, Result, UrlPattern,
    contribute::{Command, Contributions, ToolbarButton},
    ui::CommandState,
};
use serde_json::{Value, json};

use super::fixture::{Fixture, anchor};
use crate::{ProfileEvent, ProfileId, TabChange, TabEvent};

/// How often the module below was pressed.
static PRESSED: Mutex<u32> = Mutex::new(0);
static CHANGED: Condvar = Condvar::new();

/// Its button shows the address of the page on which it was pressed.
struct Pressed;

impl Module for Pressed {
    fn on_event(&mut self, context: &Context, event: &Event) -> Result<()> {
        if let Event::CommandInvoked(command) = event {
            let state = CommandState::new().title(command.page_url.clone());
            let tab = command.tab.unwrap();
            context
                .ui()?
                .set_tab_command_state("press", tab, Some(state))?;
            *PRESSED.lock().unwrap() += 1;
            CHANGED.notify_all();
        }
        Ok(())
    }
}

fn manifest() -> Manifest {
    Manifest::new("pressed", "Pressed", "1.0.0", ApiVersion::CURRENT)
        .sites([UrlPattern::all()])
        .contributes(
            Contributions::new()
                .commands([Command::new("press", "Press")])
                .toolbar([ToolbarButton::new("press")]),
        )
}

const ENTRY: ModuleEntry = ModuleEntry::new(manifest, || Box::new(Pressed));

/// The titles of the buttons after the last change.
fn titles(fixture: &mut Fixture) -> Option<Vec<Value>> {
    fixture.profile(ProfileId(1), ProfileEvent::Woken);
    let (_, messages) = fixture.take();
    let mut messages = messages.into_iter().rev();
    let changed = messages.find(|message| message["type"] == "moduleButtonsChanged")?;
    let buttons = changed["buttons"].as_array()?.iter();
    Some(buttons.map(|button| button["title"].clone()).collect())
}

#[test]
fn a_button_looks_different_in_each_tab_and_can_be_hidden() {
    const PAGE: &str = "https://a.example/";
    let mut fixture = Fixture::with_modules(&[ENTRY]);
    let address = TabChange::Address(PAGE.to_owned());
    fixture.tab(1, TabEvent::Changed(address));

    fixture.send(&json!({
        "type": "pressModuleButton", "module": "pressed", "command": "press", "anchor": anchor()
    }));
    let pressed = PRESSED.lock().unwrap();
    drop(CHANGED.wait_while(pressed, |count| *count == 0).unwrap());
    assert_eq!(titles(&mut fixture), Some(vec![json!(PAGE)]));

    fixture.send(&json!({"type": "newTab"}));
    assert_eq!(titles(&mut fixture), Some(vec![json!("Press")]));
    fixture.send(&json!({"type": "activateTab", "id": 1}));
    assert_eq!(titles(&mut fixture), Some(vec![json!(PAGE)]));

    fixture.send(&json!({
        "type": "showModuleButton", "module": "pressed", "command": "press", "shown": false
    }));
    assert_eq!(titles(&mut fixture), Some(Vec::new()));
    fixture.send(&json!({"type": "resetModuleSettings", "module": "pressed"}));
    assert_eq!(titles(&mut fixture), Some(vec![json!(PAGE)]));
}
