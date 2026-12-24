use serde::{Deserialize, Serialize};

use crate::{
    AddOn, AddOnInstallation, Appearance, BookmarkBar, Download, DownloadSettings, ExtensionAction,
    ExtensionSettings, ExternalExtension, InstalledApp, ModuleButton, ModuleSettings, Privacy,
    Profiles, SearchSettings, ShortcutGroup, Tab, TabId, TabSettings, Updates,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    Windows,
    Linux,
    MacOs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WindowState {
    pub maximized: bool,
    pub focused: bool,
    /// How many pixels of the screen the system hides at each edge of the window.
    pub hidden_edge: u32,
}

/// Everything one window of the interface shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BrowserState {
    pub platform: Platform,
    pub window: WindowState,
    /// The installed website that has this window for itself. It is the only tab.
    pub app: Option<InstalledApp>,
    /// In the order of the tab bar.
    pub tabs: Vec<Tab>,
    pub active_tab: Option<TabId>,
    pub tab_settings: TabSettings,
    /// Whether a tab can move to another window on this system.
    pub can_transfer_tabs: bool,
    pub extensions: Vec<ExtensionAction>,
    pub external_extensions: Vec<ExternalExtension>,
    pub extension_settings: ExtensionSettings,
    pub appearance: Appearance,
    /// Buttons of modules for the visible tab.
    pub module_buttons: Vec<ModuleButton>,
    /// Modules that have settings or buttons.
    pub modules: Vec<ModuleSettings>,
    /// The add-ons for Meow itself, which the user installed from files.
    pub add_ons: Vec<AddOn>,
    pub add_on_installation: AddOnInstallation,
    pub search: SearchSettings,
    /// In the order of the settings.
    pub shortcuts: Vec<ShortcutGroup>,
    pub privacy: Privacy,
    pub profiles: Profiles,
    pub updates: Updates,
    /// The downloads of the profile since it opened, the newest first.
    pub downloads: Vec<Download>,
    pub download_settings: DownloadSettings,
    /// Where files are saved.
    pub download_folder: String,
    /// Whether the visible page is a bookmark.
    pub page_saved: bool,
    /// Empty while the bookmarks bar is switched off.
    pub bookmark_bar: BookmarkBar,
}
