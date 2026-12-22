//! Tabs, windows, sessions, settings and commands.
//!
//! This crate defines the traits that the engine and the platform implement. It knows neither of them.

mod address;
mod application;
mod clock;
mod closed_tabs;
mod engine;
mod extension;
mod folders;
mod launch;
mod modules;
mod profile;
mod removal;
mod route;
mod session;
mod settings;
mod shortcut;
mod store;
mod tabs;
mod updates;
mod website;
mod window;
mod writer;

pub use application::{Application, Environment, Preparation};
pub use clock::{Clock, system_time};
pub use engine::{
    Arguments, ClickTarget, Engine, EngineEvent, EngineFolders, EventHandler, Insets, MediaKind,
    MenuAction, MenuChoice, MenuEntry, ModulePlace, NavigationStep, NewProfile, NewTab,
    PageCommand, ProfileEvent, TabChange, TabEvent, WindowContent, WindowEvent, WindowId,
};
pub use extension::{Extension, ExtensionSource, ExtensionStatus, ManifestError};
pub use folders::{Folders, ProfileFolder};
pub use launch::Launch;
pub use meow_ui_protocol::{
    Anchor, ConnectionPrivacy, ExtensionId, HttpsMode, Menu, Platform, ProfileEntry, ProfileId,
    Rect, SecureDns, Site, TabId, UpdateChannel, UpdateMode, UpdateObstacle, UpdateSettings,
    UpdateStatus, WebsitePrivacy, WindowState,
};
pub use modules::{Additions, IsolatedScript, OwnPages, WebHooks};
pub use settings::{ApplicationSettings, Settings};
pub use shortcut::{Key, KeyPress};
pub use store::{Configuration, Store};
pub use updates::UpdateService;
pub use website::{host_of, is_third_party};
