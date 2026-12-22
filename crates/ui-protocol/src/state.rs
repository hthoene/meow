use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    Appearance, ExtensionAction, ExtensionSettings, ExternalExtension, ModuleButton,
    ModuleSettings, Privacy, Profiles, Updates,
};

/// Identifies a tab for as long as the browser runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TabId(pub u32);

/// One tab. `Debug` hides what the user visits to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    pub id: TabId,
    /// Empty until the page has a title.
    pub title: String,
    /// The full address. Empty for a new tab.
    pub url: String,
    /// The site icon as a `data:` or `meow:` address, so showing it never uses the network.
    pub icon: Option<String>,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

impl fmt::Debug for Tab {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tab")
            .field("id", &self.id)
            .field("loading", &self.loading)
            .finish_non_exhaustive()
    }
}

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
