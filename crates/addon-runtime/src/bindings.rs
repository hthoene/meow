//! Types and traits generated from the interface description.

wasmtime::component::bindgen!({
    path: "../module-api/wit",
    world: "add-on",
    with: { "meow:module/events.event": crate::event::EventHandle },
});

pub(crate) use meow::module::{
    clipboard, downloads, events, host, http, network, notifications, pages, settings, storage,
    tabs, themes, timers, types, ui, windows,
};
