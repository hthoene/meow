//! Messages between the browser core and its interface.
//!
//! These types are the only definition of the contract. `ui/src/protocol.ts` is generated from
//! them, and a test fails when the two differ. Run it with
//! `MEOW_UPDATE_PROTOCOL=1` to write the file. Both directions carry one JSON object per message.

mod account;
mod add_on;
mod app;
mod appearance;
mod bookmark;
mod browsing_data;
mod command;
mod default_browser;
mod download;
mod error_page;
mod event;
mod extension;
mod find_bar;
mod history;
mod main_menu;
mod menu;
mod module;
mod other_browser;
mod page;
mod page_steps;
mod place;
mod privacy;
mod profile;
mod question;
mod search;
mod shortcut;
mod state;
mod suggestion;
mod tab;
mod transfer;
#[cfg(test)]
mod typescript;
mod update;
mod warning;
mod website;
mod zoom;

pub use account::{Account, AccountCommand, AccountId, AccountMenu, AccountName, TabAccount};
pub use add_on::{
    AddOn, AddOnAccess, AddOnInstallation, AddOnOffer, AddOnPermission, AddOnProblem, AddOnState,
    ReplacedAddOn, VersionOrder,
};
pub use app::{AppCommand, AppId, AppOffer, InstalledApp};
pub use appearance::{
    AddressBarWidth, Appearance, ColorMode, Colors, HexColor, InvalidColor, Layout, TabPlacement,
};
pub use bookmark::{
    Bookmark, BookmarkBar, BookmarkCommand, BookmarkContent, BookmarkId, BookmarkList,
    BookmarkMenu, BookmarkMenuTopic, BookmarkName,
};
pub use browsing_data::{BrowsingData, BrowsingDataCommand, TimeSpan};
pub use command::{SettingsPlace, UiCommand};
pub use default_browser::DefaultBrowser;
pub use download::{
    Danger, Download, DownloadAction, DownloadButton, DownloadFailure, DownloadId,
    DownloadSettings, DownloadState,
};
pub use error_page::{CertificateFlaw, ErrorPage, PageProblem};
pub use event::UiEvent;
pub use extension::{
    ExtensionAccess, ExtensionAction, ExtensionId, ExtensionPermission, ExtensionSettings,
    ExternalExtension,
};
pub use find_bar::{FindBar, FindCommand, FindInput, FindResult, FindText};
pub use history::{ClosedPage, HistoryCommand, HistoryList, HistorySearch, PageVisit, SearchText};
pub use main_menu::{MainMenuEntry, ShownMenu};
pub use menu::Menu;
pub use module::{
    ModuleButton, ModuleButtonChoice, ModuleSetting, ModuleSettings, SettingControl, SettingOption,
    SettingValue, SettingsArea, TimeUnit, TimeUnitLimits,
};
pub use other_browser::{
    BrowserKind, ImportCommand, ImportProblem, ImportResult, Imported, OtherProfile,
};
pub use page::{PageAction, TabMedia};
pub use page_steps::{PageStep, PageSteps};
pub use place::{Anchor, Rect};
pub use privacy::{
    ConnectionPrivacy, DnsServer, HttpsMode, InvalidDnsServer, InvalidSite, Privacy, SecureDns,
    Site, WebsitePrivacy,
};
pub use profile::{
    FirstProfile, Password, PasswordAction, PasswordProblem, ProfileButton, ProfileChoice,
    ProfileEntry, ProfileId, ProfileLook, ProfileName, ProfileOptions, ProfileStep, ProfileSymbol,
    Profiles,
};
pub use question::{
    MessageReply, PageQuestion, PageText, Permission, QuestionAnswer, QuestionId, QuestionTopic,
};
pub use search::{InvalidSearchAddress, SearchAddress, SearchEngine, SearchSettings};
pub use shortcut::{
    BrowserAction, Shortcut, ShortcutCommand, ShortcutGroup, ShortcutOwner, ShortcutProblem,
    ShortcutTopic,
};
pub use state::{BrowserState, Platform, WindowState};
pub use suggestion::{AddressInput, Suggestion, SuggestionCommand, SuggestionKind, SuggestionList};
pub use tab::{
    ClosedTab, ClosedTabId, GroupName, StartTabs, Tab, TabId, TabMenu, TabMenuContent,
    TabMenuTopic, TabPlace, TabSettings, TabTransfer,
};
pub use transfer::{DragImage, IncomingTab, OtherWindow, Point, TransferCommand, WindowId};
pub use update::{
    UpdateChannel, UpdateMode, UpdateObstacle, UpdateSettings, UpdateStatus, Updates,
};
pub use warning::{PageAddress, Threat, Warning, WarningId};
pub use website::{
    BlockedPopup, Certificate, Connection, DecidedWebsite, Decision, PopupId, SitePermission,
    WebsiteCommand, WebsiteDetails, WebsiteName,
};
pub use zoom::{Zoom, ZoomStep};
