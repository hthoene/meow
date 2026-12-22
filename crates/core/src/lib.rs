//! Tabs, windows, sessions, settings and commands.
//!
//! This crate defines the traits that the engine and the platform implement. It knows neither of them.

mod address;
mod application;
mod engine;
mod extension;
mod folders;
mod launch;
mod modules;
mod profile;
mod removal;
mod settings;
mod shortcut;
mod store;
mod tabs;
mod website;
mod window;

pub use application::{Application, Environment, Preparation};
pub use engine::{
    Arguments, Engine, EngineEvent, EngineFolders, EventHandler, Insets, NavigationStep,
    NewProfile, NewTab, PageCommand, ProfileEvent, TabChange, TabEvent, WindowContent, WindowEvent,
    WindowId,
};
pub use extension::{Extension, ExtensionSource, ExtensionStatus, ManifestError};
pub use folders::{Folders, ProfileFolder};
pub use launch::Launch;
pub use meow_ui_protocol::{
    ConnectionPrivacy, ExtensionId, HttpsMode, Platform, ProfileEntry, ProfileId, Rect, SecureDns,
    Site, TabId, WebsitePrivacy, WindowState,
};
pub use modules::{Additions, IsolatedScript, WebHooks};
pub use settings::{ApplicationSettings, Settings, UpdateMode, UpdateSettings};
pub use shortcut::{Key, KeyPress};
pub use store::{Configuration, Store};
pub use website::{host_of, is_third_party};
