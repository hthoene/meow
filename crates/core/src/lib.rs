//! Tabs, windows, sessions, settings and commands.
//!
//! This crate defines the traits that the engine and the platform implement. It knows neither of them.

mod address;
mod browser;
mod engine;
mod extension;
mod modules;
mod settings;
mod shortcut;
mod tabs;
mod website;

pub use browser::Browser;
pub use engine::{
    Engine, EngineEvent, EventHandler, Insets, NavigationStep, NewTab, PageCommand, TabChange,
};
pub use extension::{Extension, ExtensionSource, ExtensionStatus, ManifestError};
pub use meow_ui_protocol::{
    ExtensionId, HttpsMode, Platform, Privacy, Rect, SecureDns, Site, TabId, WindowState,
};
pub use modules::{Additions, Environment, IsolatedScript, Modules, WebHooks};
pub use settings::{Settings, SettingsStore, UpdateMode, UpdateSettings};
pub use shortcut::{Key, KeyPress};
pub use website::{host_of, is_third_party};
