//! Implements the engine traits of `meow-core` with CEF. No other crate uses CEF.
//!
//! The window consists of several native windows, because CEF allows only one view of a complete
//! Chrome browser per window, and only such views support extensions:
//!
//! - The main window shows the interface.
//! - Every tab is a frameless window of its own. It belongs to the main window and lies exactly on
//!   the area for the page. Only the active one is visible.
//! - The popup of an extension is a third kind of window that closes when it loses the focus.
//! - A window that never appears lets Meow switch extensions on and off, see `manage`.
#![expect(
    clippy::transmute_ptr_to_ptr,
    reason = "comes from the macros of the cef crate that implement its interfaces"
)]

mod answer;
mod app;
mod background;
mod bridge;
mod click;
mod client;
mod commands;
mod documents;
mod engine;
mod error;
mod extensions;
mod fetch;
mod icon;
mod inspector;
mod interface;
mod keys;
mod manage;
mod navigation;
mod page_code;
mod page_scheme;
mod popup;
mod privacy;
mod process;
mod profile;
mod response_filter;
mod state;
mod tab;
mod web_requests;
mod window;

pub use engine::CefEngine;
pub use error::EngineError;
#[doc(hidden)]
pub use process::entry;
pub use process::{Config, Icon, StartBrowser};
