#![warn(missing_docs)]
//! Warns before a website opens that is known for phishing, malware or fraud.
//!
//! The domains come from public lists, which are downloaded while Meow runs. Every page is compared with them
//! on this computer, so nobody learns which websites are visited.

mod catalog;
mod domains;
mod german;
mod guard;
mod manifest;
mod module;
mod options;

use meow_module_api::ModuleEntry;

/// Registers the module with Meow.
pub const MODULE: ModuleEntry = ModuleEntry::new(manifest::manifest, || {
    Box::<module::DangerousWebsites>::default()
});
