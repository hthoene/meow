#![warn(missing_docs)]
//! Shows JSON and XML with colours, line numbers, groups that fold and a search instead of as plain text.
//!
//! The module only chooses the documents. What they look like is a script, which is written in TypeScript in
//! `ui/src/json-xml` and runs in the document itself. The module never sees the content.

mod german;
mod manifest;
mod module;
mod viewer;

use meow_module_api::ModuleEntry;

/// Registers the module with Meow.
pub const MODULE: ModuleEntry = ModuleEntry::new(manifest::manifest, || Box::new(module::JsonXml));
