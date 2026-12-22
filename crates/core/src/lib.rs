//! Tabs, windows, sessions, settings and commands.
//!
//! This crate defines the traits that the engine and the platform implement. It knows neither of them.

mod address;
mod browser;
mod engine;
mod extension;
mod settings;
mod shortcut;
mod tabs;

pub use browser::Browser;
pub use engine::{Engine, EngineEvent, EventHandler, Insets, NewTab, TabChange};
pub use extension::{Extension, ManifestError};
pub use meow_ui_protocol::{ExtensionId, Platform, Rect, TabId, WindowState};
pub use settings::{Settings, SettingsStore, UpdateMode, UpdateSettings};
pub use shortcut::{Key, KeyPress};
