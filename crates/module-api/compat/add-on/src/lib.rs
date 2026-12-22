//! An add-on that uses every area of the interface and logs what it receives.

mod bindings {
    wit_bindgen::generate!({ path: "../../wit", world: "add-on" });
}
mod calls;

use bindings::{
    exports::meow::module::lifecycle::Guest,
    meow::module::{events::Event, host, types::Error},
};

struct AddOn;

bindings::export!(AddOn with_types_in bindings);

fn log(message: &str) {
    host::log("info", message);
}

impl Guest for AddOn {
    fn start(reason: String, previous_version: Option<String>) -> Result<(), Error> {
        log(&format!("start {reason} {previous_version:?}"));
        Ok(())
    }

    fn on_event(event: &Event) -> Result<(), Error> {
        let kind = event.kind();
        match event.command() {
            Some(command) if command.command == "crash" => panic!("on purpose"),
            Some(command) if command.command == "hang" => hang(),
            Some(command) if command.command == "fill-memory" => fill_memory(),
            Some(command) if command.command == "fail" => {
                return Err(Error {
                    kind: "io".to_owned(),
                    message: "on purpose".to_owned(),
                });
            }
            Some(command) if command.command == "run" => calls::use_everything()?,
            _ => {}
        }
        log(&format!("{kind}: {}", describe(event)));
        Ok(())
    }

    fn stop(reason: String) -> Result<(), Error> {
        log(&format!("stop {reason}"));
        Ok(())
    }
}

fn hang() -> ! {
    loop {
        std::hint::spin_loop();
    }
}

fn fill_memory() {
    let mut blocks = Vec::new();
    loop {
        blocks.push(std::hint::black_box(vec![1_u8; 1 << 20]));
    }
}

/// Everything the event carries, without what does not belong to it.
fn describe(event: &Event) -> String {
    let parts = [
        event
            .tab()
            .map(|part| format!("{part:?} {:?}", event.tab_changes())),
        event.tab_activation().map(|part| format!("{part:?}")),
        event.closing().map(|part| format!("{part:?}")),
        event.window().map(|part| format!("{part:?}")),
        event.navigation().map(|part| format!("{part:?}")),
        event.download().map(|part| format!("{part:?}")),
        event.theme().map(|part| format!("{part:?}")),
        event.browsing_data().map(|part| format!("{part:?}")),
        event.memory_pressure(),
        event.command().map(|part| format!("{part:?}")),
        event.surface_message().map(|part| format!("{part:?}")),
        event.page_message().map(|part| format!("{part:?}")),
        event.suggestion_query().map(|part| format!("{part:?}")),
        event.setting().map(|part| format!("{part:?}")),
        event.permission(),
        event.timer(),
        event.fetch().map(|part| format!("{part:?}")),
        event.script().map(|part| format!("{part:?}")),
        event.notification_click().map(|part| format!("{part:?}")),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" | ")
}
