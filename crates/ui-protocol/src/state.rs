use serde::{Deserialize, Serialize};

use crate::{
    Appearance, ExtensionAction, ExtensionSettings, ExternalExtension, ModuleButton,
    ModuleSettings, Privacy, Profiles, Tab, TabId, TabSettings, Updates,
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
}

/// Everything one window of the interface shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BrowserState {
    pub platform: Platform,
    pub window: WindowState,
    /// In the order of the tab bar.
    pub tabs: Vec<Tab>,
    pub active_tab: Option<TabId>,
    pub tab_settings: TabSettings,
    pub extensions: Vec<ExtensionAction>,
    pub external_extensions: Vec<ExternalExtension>,
    pub extension_settings: ExtensionSettings,
    pub appearance: Appearance,
    /// Buttons of modules for the visible tab.
    pub module_buttons: Vec<ModuleButton>,
    /// Modules that have settings or buttons.
    pub modules: Vec<ModuleSettings>,
    pub privacy: Privacy,
    pub profiles: Profiles,
    pub updates: Updates,
    /// Whether this Meow was built with a key for Google Safe Browsing. Without one it stays off.
    pub has_safe_browsing: bool,
}
