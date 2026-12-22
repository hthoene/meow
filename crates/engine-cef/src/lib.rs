//! Implements the engine traits of `meow-core` with CEF. No other crate uses CEF.
//!
//! The window consists of several native windows, because CEF allows only one view of a complete
//! Chrome browser per window, and only such views support extensions:
//!
//! - The main window shows the interface.
//! - Every tab is a frameless window of its own. It belongs to the main window and lies exactly on
//!   the area for the page. Only the active one is visible.
//! - The popup of an extension is a third kind of window that closes when it loses the focus.
#![expect(
    clippy::transmute_ptr_to_ptr,
    reason = "comes from the macros of the cef crate that implement its interfaces"
)]

mod app;
mod bridge;
mod click;
mod client;
mod commands;
mod engine;
mod error;
mod extensions;
mod icon;
mod interface;
mod keys;
mod navigation;
mod popup;
mod privacy;
mod process;
mod profile;
mod state;
mod tab;
mod window;

pub use engine::CefEngine;
pub use error::EngineError;
#[doc(hidden)]
pub use process::entry;
pub use process::{Config, Icon, StartBrowser};
