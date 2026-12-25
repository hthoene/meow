#![warn(missing_docs)]
//! Interface between Meow and its feature modules.
//!
//! Every feature of Meow is a [`Module`]: ad blocking, bookmarks, history and so on. A module depends on this
//! crate only. It knows neither the browser engine nor other modules.
//!
//! # Parts
//!
//! - [`Manifest`]: what a module is called, needs and adds to the browser. Pure data, so Meow can show menus,
//!   shortcuts and settings without starting the module.
//! - [`Module`] and [`ModuleEntry`]: what a feature implements and how it is registered.
//! - [`Context`]: how it reaches the browser, one area per method.
//! - [`Event`]: what it hears about.
//! - [`RequestFilter`](network::RequestFilter), [`DocumentHook`](pages::DocumentHook),
//!   [`DocumentViewer`](pages::DocumentViewer) and [`NavigationGuard`](navigation::NavigationGuard): direct
//!   calls for the places where a page waits for the answer.
//!
//! # Compatibility
//!
//! The interface only grows. A module that was written for version 1.0 compiles against and runs on every
//! later 1.x, and an external add-on does so without being rebuilt. `COMPATIBILITY.md` next to this crate has
//! the rules for changing the interface, and `cargo xtask api-check` enforces them.
//!
//! What that means for the code of a module:
//!
//! - Data types are created with `new` and one method per optional field, so they can gain fields.
//! - Enums can gain values. A `match` on one needs a `_` arm.
//! - [`ApiVersion`] says what a module was built for, and [`HostInfo`](host::HostInfo) what the browser
//!   offers.

#[macro_use]
mod macros;

mod context;
pub mod contribute;
pub mod downloads;
mod error;
pub mod event;
pub mod feature;
pub mod host;
mod manifest;
mod module;
pub mod navigation;
pub mod network;
pub mod notifications;
pub mod pages;
mod pattern;
mod permission;
mod runner;
pub mod settings;
mod shortcut;
pub mod storage;
pub mod system;
pub mod tabs;
#[cfg(feature = "testing")]
pub mod testing;
pub mod theme;
mod time_span;
mod translation;
pub mod ui;
mod version;

pub use crate::{
    context::Context,
    error::{Error, ErrorKind, Result},
    event::{Event, EventKind},
    host::LogLevel,
    manifest::{Incompatible, Manifest, StartMode},
    module::{Module, ModuleEntry, StartReason, StopReason},
    pattern::UrlPattern,
    permission::{Grants, Permission},
    shortcut::Shortcut,
    translation::Translation,
    version::ApiVersion,
};
