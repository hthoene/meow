#![warn(missing_docs)]
//! Blocks advertising and trackers: their requests, and what is left of them in web pages.
//!
//! The rules come from public filter lists. They are downloaded while Meow runs and are not part of it,
//! because their licenses differ from Meow's. Every list is kept until a newer one has arrived completely.

mod catalog;
mod check;
mod compile;
mod german;
mod manifest;
mod module;
mod options;
mod page_hook;
mod page_messages;
mod protection;
mod request_filter;
mod resources;
mod sites;
mod store;
mod updates;

use meow_module_api::ModuleEntry;

/// Registers the module with Meow.
pub const MODULE: ModuleEntry =
    ModuleEntry::new(manifest::manifest, || Box::<module::AdBlocking>::default());
