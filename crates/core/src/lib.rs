//! Tabs, windows, sessions, settings and commands.
//!
//! This crate defines the traits that the engine and the platform implement. It knows neither of them.

mod accounts;
mod add_ons;
mod address;
mod application;
mod apps;
mod backdrop;
mod bookmarks;
mod clock;
mod closed_tabs;
mod completion;
mod default_browser;
mod downloads;
mod engine;
mod extension;
mod file_opener;
mod folders;
mod history;
mod icon_table;
mod launch;
mod modules;
mod opening;
mod profile;
mod programs;
mod query;
mod removal;
mod route;
mod search;
mod secrets;
mod session;
mod settings;
mod shortcut;
mod site_access;
mod store;
mod stored_file;
mod tabs;
mod updates;
mod visits;
mod website;
mod window;
mod window_place;
mod writer;

pub use add_ons::{AddOnFault, AddOnRunner, ReadComponent};
pub use application::{Application, Environment, Preparation};
pub use apps::{AppEntries, AppEntry, AppIcon, AppIcons, app_system_name};
pub use backdrop::Backdrop;
pub use clock::{Clock, system_time};
pub use default_browser::DefaultBrowserService;
pub use engine::{
    AccountStorage, AppWindow, Arguments, ClickTarget, DialogId, DialogKind, DialogRequest, Domain,
    DownloadReport, DownloadRequest, DownloadStatus, DragImage, Engine, EngineEvent, EngineFolders,
    EngineTool, EventHandler, Extent, FindStep, Insets, MediaKind, MenuAction, MenuChoice,
    MenuEntry, ModulePlace, NavigationStep, NewProfile, NewTab, PageCommand, PageFailure,
    PagePlace, PermissionRequest, PermissionRequestId, PermissionSite, PointerSpot, ProfileEvent,
    Reminder, Sites, Storage, SuggestionWindow, TabChange, TabEvent, TabMover, TabPage, TabPages,
    WebsiteData, WindowContent, WindowEvent,
};
pub use extension::{Extension, ExtensionSource, ExtensionStatus, ManifestError};
pub use file_opener::FileOpener;
pub use folders::{Folders, ProfileFolder};
pub use launch::{Launch, Protection};
pub use meow_other_browsers::Place as OtherBrowserPlace;
pub use meow_ui_protocol::{
    Anchor, AppId, BlockedPopup, BrowserAction, BrowsingData, Certificate, CertificateFlaw,
    Connection, ConnectionPrivacy, Danger, Decision, DefaultBrowser, DownloadFailure, DownloadId,
    DownloadSettings, ExtensionId, FindCommand, FindResult, FindText, HttpsMode, ImportProblem,
    Imported, Menu, MessageReply, PageAction, PageAddress, PageProblem, PageText, Password,
    Permission, Platform, Point, PopupId, ProfileEntry, ProfileId, QuestionAnswer, Rect, SecureDns,
    Site, SitePermission, TabId, TimeSpan, UpdateChannel, UpdateMode, UpdateObstacle,
    UpdateSettings, UpdateStatus, WebsitePrivacy, WindowId, WindowState, Zoom, ZoomStep,
};
pub use modules::{Additions, DocumentView, IsolatedScript, Kept, OwnFile, OwnPages, WebHooks};
pub use programs::Programs;
pub use secrets::{OpenedSecret, ProtectedSecret, Secrets};
pub use settings::{ApplicationSettings, Settings};
pub use shortcut::{Key, KeyPress, KeyUse};
pub use store::{Configuration, Store};
pub use stored_file::StoredFile;
pub use updates::{RestartReason, UpdateService};
pub use website::{host_of, is_third_party};
pub use window_place::{Area, WindowPlace};
