//! Implements the engine traits of `meow-core` with CEF. No other crate uses CEF.
//!
//! A window consists of several native windows, because CEF allows only one view of a complete Chrome
//! browser per window, and only such views support extensions:
//!
//! - The main one shows the interface.
//! - Every tab is a frameless window of its own. It belongs to the main one and lies exactly on
//!   the area for the page. Only the active one is visible.
//! - The popup of an extension is a third kind of window that closes when it loses the focus.
//! - The find bar lies above the page, in the window of its tab.
//! - Windows that never appear tell what CEF does not, see `background_page`. Another
//!   one lets Meow switch extensions on and off, see `manage`. A third one keeps a second storage for
//!   websites, see `second_storage`.
//!
//! All profiles run in one process. Each one is a request context with a folder of its own. That
//! opens a second one much faster than another process would, and costs less memory.
#![expect(
    clippy::transmute_ptr_to_ptr,
    reason = "comes from the macros of the cef crate that implement its interfaces"
)]

mod answer;
mod app;
mod app_icons;
mod background;
mod background_page;
mod blocked_popups;
mod bridge;
mod browsing_data;
mod canvas;
mod chrome_entries;
mod chrome_windows;
mod click;
mod client;
mod commands;
mod connection;
mod content_size;
mod context_menu;
mod crash;
mod databases;
mod deliveries;
mod dialogs;
mod display;
mod document_view;
mod documents;
mod downloads;
mod drag_image;
mod early_typing;
mod engine;
mod error;
mod error_page;
mod extensions;
mod features;
mod fetch;
mod find_bar;
mod first_paint;
mod first_profile;
mod floating;
mod hang;
mod hidden_page;
mod hooks;
mod icon;
mod inspector;
mod interface;
mod keys;
mod links;
mod local_state;
mod manage;
mod manifest;
mod media_access;
mod navigation;
mod page_code;
mod page_icons;
mod page_scheme;
mod page_use;
mod passwords;
mod permissions;
mod popup;
mod privacy;
mod process;
mod profile;
mod programs;
mod protocol;
mod quiet;
#[cfg_attr(target_os = "macos", path = "redirect/missing.rs")]
mod redirect;
mod release;
mod response_filter;
mod second_storage;
mod sessions;
mod site_permissions;
mod sleep;
mod sound;
mod state;
mod suggestions;
mod tab;
mod tab_pages;
#[cfg(not(target_os = "macos"))]
mod title_bar;
mod tools;
#[cfg(target_os = "linux")]
mod unfilled;
mod web_requests;
mod window;
mod xml_text;
mod zoom;

pub use engine::CefEngine;
pub use error::EngineError;
#[cfg(target_os = "windows")]
pub use process::IdentifyWindow;
#[doc(hidden)]
pub use process::entry;
pub use process::{AfterEnd, Config, Icon, StartBrowser};
