#![warn(missing_docs)]
//! Gathers tabs that nobody used for a while in one entry per website and puts them to sleep. After a longer
//! time, it closes them.
//!
//! The age of a tab is the time since it was visible last, but longer breaks without Meow only count in part.
//! Two tabs that the user switches between share their age. The browser makes sure that a tab in use stays.

mod activity;
mod german;
mod manifest;
mod module;
mod options;
mod pairs;
mod plan;

use meow_module_api::ModuleEntry;

/// Registers the module with Meow.
pub const MODULE: ModuleEntry =
    ModuleEntry::new(manifest::manifest, || Box::<module::TidyTabs>::default());
