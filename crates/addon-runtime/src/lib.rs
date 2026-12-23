//! Runs external add-ons.
//!
//! An add-on is a WebAssembly component that implements the world `add-on` from `crates/module-api/wit`. To
//! the rest of Meow it is an ordinary [`Module`](meow_module_api::Module), so built-in modules and add-ons
//! share permissions, events and life cycle.
//!
//! An add-on can only reach what the interface gives it: it has no access to files, the network or the
//! memory of the browser. It is ended when it crashes, uses too much memory or blocks for too long.
//!
//! An add-on built for an older interface needs no translation. The interface only grows, so everything it
//! imports is still there with the same types, and WebAssembly components are linked by compatible versions.

mod add_on;
mod bindings;
mod convert;
mod event;
mod outline;
mod parse;
mod runtime;
mod services;
mod state;
mod surface;

pub use crate::{
    add_on::AddOn,
    runtime::{Limits, LoadError, Runtime},
};
