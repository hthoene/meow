//! Runs a script in all tabs with a website when its page asks for it, and tells the page what became of it.

mod bindings {
    wit_bindgen::generate!({ path: "../../../crates/module-api/wit", world: "add-on" });
}

use bindings::{
    exports::meow::module::lifecycle::Guest,
    meow::module::{events::Event, pages, tabs, types::Error, ui},
};

/// Leaves a mark in the address of the page.
const SCRIPT: &str = "location.hash = 'ran'";

struct AddOn;

bindings::export!(AddOn with_types_in bindings);

impl Guest for AddOn {
    fn start(_: String, _: Option<String>) -> Result<(), Error> {
        Ok(())
    }

    fn on_event(event: &Event) -> Result<(), Error> {
        if event.surface_message().is_some() {
            let websites = tabs::list(None)?.into_iter().filter(|tab| tab.url.starts_with("http"));
            for tab in websites {
                let run = pages::ScriptRun {
                    script: SCRIPT.to_owned(),
                    world: "page".to_owned(),
                };
                pages::run_script(tab.id, &run)?;
                ui::broadcast("index", "\"asked\"")?;
            }
        }
        match event.script() {
            Some(script) if script.outcome.is_ok() => ui::broadcast("index", "\"ran\""),
            Some(_) => ui::broadcast("index", "\"refused\""),
            None => Ok(()),
        }
    }

    fn stop(_: String) -> Result<(), Error> {
        Ok(())
    }
}
