use serde::{Deserialize, Serialize};

use crate::{
    AddOn, AddOnInstallation, Appearance, BrowserState, Download, DownloadSettings, EntryName,
    ExtensionAction, ExtensionSettings, ExternalExtension, Menu, ModuleButton, ModuleSettings,
    PageAddress, PasswordAction, PasswordProblem, Privacy, ProfileChoice, Profiles, Tab, TabId,
    TabMenu, TabSettings, Updates, Warning, WarningId, WindowState,
};

/// What the core reports to the interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UiEvent {
    /// The whole state, sent in answer to [`UiCommand::Ready`](crate::UiCommand::Ready).
    Snapshot {
        state: Box<BrowserState>,
    },
    TabOpened {
        tab: Tab,
        index: u32,
    },
    /// Any property of the tab changed.
    TabUpdated {
        tab: Tab,
    },
    TabClosed {
        id: TabId,
    },
    /// The tab is now at `index`, counted without its old place.
    TabMoved {
        id: TabId,
        index: u32,
    },
    TabActivated {
        id: TabId,
    },
    /// The tabs are in this entry now, or in the bar itself.
    TabsGathered {
        ids: Vec<TabId>,
        name: Option<EntryName>,
    },
    /// Meow closed tabs that nobody used. For some minutes, the interface offers
    /// [`UiCommand::ReturnTidiedTabs`](crate::UiCommand::ReturnTidiedTabs). Zero tabs end that.
    TabsTidied {
        count: u32,
        minutes: u32,
    },
    TabSettingsChanged {
        settings: TabSettings,
    },
    TabMenu {
        menu: Box<TabMenu>,
    },
    WindowChanged {
        window: WindowState,
    },
    ExtensionsChanged {
        extensions: Vec<ExtensionAction>,
    },
    ExternalExtensionsChanged {
        extensions: Vec<ExternalExtension>,
    },
    ExtensionSettingsChanged {
        settings: ExtensionSettings,
    },
    AppearanceChanged {
        appearance: Appearance,
    },
    /// The visible tab has other buttons of modules, or they look different.
    ModuleButtonsChanged {
        buttons: Vec<ModuleButton>,
    },
    /// A module opens the panel of one of its buttons. The interface knows where the button is and
    /// answers with [`UiCommand::PressModuleButton`](crate::UiCommand::PressModuleButton).
    ModulePanelRequested {
        module: String,
        command: String,
    },
    /// Settings of modules have other values, or their texts another language.
    ModulesChanged {
        modules: Vec<ModuleSettings>,
    },
    AddOnsChanged {
        add_ons: Vec<AddOn>,
    },
    AddOnInstallationChanged {
        installation: AddOnInstallation,
    },
    PrivacyChanged {
        privacy: Privacy,
    },
    ProfilesChanged {
        profiles: Profiles,
    },
    UpdatesChanged {
        updates: Updates,
    },
    /// The list of downloads, the newest first.
    DownloadsChanged {
        downloads: Vec<Download>,
    },
    DownloadSettingsChanged {
        settings: DownloadSettings,
        folder: String,
    },
    /// The user pressed the shortcut for the menu, or has to answer its question. The interface
    /// opens it like after [`UiEvent::ProfileMenuRequested`].
    DownloadMenuRequested {
        menu: Menu,
    },
    /// The whole state of the window that asks for a profile, sent in answer to
    /// [`UiCommand::Ready`](crate::UiCommand::Ready) and after every change.
    ProfileChoice {
        choice: ProfileChoice,
    },
    /// The result of a command with a password, for the window that sent it. No problem means that it
    /// is done, or that the profile is about to be converted.
    PasswordAnswered {
        action: PasswordAction,
        problem: Option<PasswordProblem>,
    },
    /// The user pressed the shortcut for the menu with the profiles. The interface knows where it
    /// belongs and answers with [`UiCommand::OpenMenu`](crate::UiCommand::OpenMenu).
    ProfileMenuRequested,
    Warning {
        warning: Warning,
    },
    /// The website can take the place of the warning.
    WarningIgnored {
        id: WarningId,
        address: PageAddress,
    },
    /// Moves the keyboard focus into the address bar and selects its text.
    FocusAddressBar,
}
