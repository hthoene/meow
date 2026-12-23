//! Messages between the browser core and its interface.
//!
//! These types are the only definition of the contract. `ui/src/protocol.ts` is generated from
//! them, and a test fails when the two differ. Run it with
//! `MEOW_UPDATE_PROTOCOL=1` to write the file. Both directions carry one JSON object per message.

mod add_on;
mod appearance;
mod bookmark;
mod command;
mod download;
mod event;
mod extension;
mod find_bar;
mod main_menu;
mod module;
mod page;
mod place;
mod privacy;
mod profile;
mod question;
mod state;
mod tab;
#[cfg(test)]
mod typescript;
mod update;
mod warning;
mod website;
mod zoom;

pub use add_on::{
    AddOn, AddOnAccess, AddOnInstallation, AddOnOffer, AddOnPermission, AddOnProblem, AddOnState,
    ReplacedAddOn, VersionOrder,
};
pub use appearance::{
    AddressBarWidth, Appearance, ColorMode, Colors, HexColor, InvalidColor, Layout, TabPlacement,
};
pub use bookmark::{
    Bookmark, BookmarkBar, BookmarkCommand, BookmarkContent, BookmarkId, BookmarkList,
    BookmarkMenu, BookmarkMenuTopic, BookmarkName,
};
pub use command::{AddressInput, Menu, SettingsPlace, UiCommand};
pub use download::{
    Danger, Download, DownloadAction, DownloadButton, DownloadFailure, DownloadId,
    DownloadSettings, DownloadState,
};
pub use event::UiEvent;
pub use extension::{
    ExtensionAccess, ExtensionAction, ExtensionId, ExtensionPermission, ExtensionSettings,
    ExternalExtension,
};
pub use find_bar::{FindBar, FindCommand, FindResult, FindText};
pub use main_menu::{MainMenuEntry, ShownMenu};
pub use module::{
    ModuleButton, ModuleButtonChoice, ModuleSetting, ModuleSettings, SettingControl, SettingOption,
    SettingValue, SettingsArea,
};
pub use page::{PageAction, TabMedia};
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
pub use question::{PageQuestion, Permission, QuestionId, QuestionTopic};
pub use state::{BrowserState, Platform, WindowState};
pub use tab::{
    ClosedTab, ClosedTabId, GroupName, StartTabs, Tab, TabId, TabMenu, TabMenuContent,
    TabMenuTopic, TabPlace, TabSettings,
};
pub use update::{
    UpdateChannel, UpdateMode, UpdateObstacle, UpdateSettings, UpdateStatus, Updates,
};
pub use warning::{PageAddress, Threat, Warning, WarningId};
pub use website::{
    BlockedPopup, Certificate, Connection, DecidedWebsite, Decision, PopupId, SitePermission,
    WebsiteCommand, WebsiteDetails, WebsiteName,
};
pub use zoom::{Zoom, ZoomStep};
