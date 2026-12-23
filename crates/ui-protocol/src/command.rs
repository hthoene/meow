use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    Anchor, Appearance, BookmarkCommand, ClosedTabId, DownloadAction, DownloadId, DownloadSettings,
    ExtensionId, ExtensionSettings, FindCommand, GroupName, MainMenuEntry, PageAction, Password,
    Privacy, ProfileId, ProfileLook, ProfileOptions, QuestionId, Rect, SettingValue, TabId,
    TabMenuTopic, TabSettings, UpdateSettings, WarningId, WebsiteCommand, ZoomStep,
};

/// What someone typed into the address bar. `Debug` hides it to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AddressInput(pub String);

impl fmt::Debug for AddressInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AddressInput(..)")
    }
}

/// Where the page with the settings opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum SettingsPlace {
    /// Where it is, or at the beginning.
    #[default]
    Anywhere,
    Profiles,
    /// The form for a new profile.
    NewProfile,
    Updates,
}

/// A menu that opens as a page of its own, above the website.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Menu {
    /// Everything that has no button of its own.
    Main,
    /// The size of the visible page.
    Zoom,
    /// What a page asks, see [`UiCommand::ShowQuestion`].
    Question,
    /// The connection and the permissions of the visible website.
    Website,
    /// The windows that the visible page could not open.
    Popups,
    Profiles,
    /// The version that waits for the user.
    Update,
    /// The menus of the tab bar, about what [`UiCommand::OpenTabMenu`] says.
    Tabs,
    Downloads,
    /// The downloads with the question whether to cancel them, because the last window closes.
    CloseWithDownloads,
    /// The same before a restart into a new version.
    RestartWithDownloads,
    /// The menus with bookmarks, about what [`BookmarkCommand::OpenMenu`] says.
    Bookmarks,
    /// Bookmarks below their folder in the bookmarks bar.
    BookmarkFolder,
    /// What the user can do with an entry of the bookmarks bar.
    BookmarkActions,
}

/// What the interface asks the core to do. Commands have no direct answer. Their effect comes
/// back as a [`UiEvent`](crate::UiEvent).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UiCommand {
    /// The page is loaded and wants a snapshot.
    Ready,
    /// The bar has this height in CSS pixels. Web pages start below it. The first message comes
    /// after the snapshot was applied, so the window can be shown without a flash of other colours.
    ///
    /// `left` and `right` are the widths of a tab list at that side, `0` without one. While one of
    /// them is set, the interface needs the whole window and web pages cover the rest of it.
    Resized {
        height: f64,
        #[serde(default)]
        left: f64,
        #[serde(default)]
        right: f64,
    },
    NewTab,
    CloseTab {
        id: TabId,
    },
    ActivateTab {
        id: TabId,
    },
    /// Shows the tab of a group that was used last.
    ActivateGroup {
        name: GroupName,
    },
    /// Puts a tab in front of another one, or at the end. The core always answers with
    /// [`UiEvent::TabMoved`](crate::UiEvent::TabMoved) while the tab is open, even if it stays where
    /// it is because `before` was closed.
    MoveTab {
        id: TabId,
        before: Option<TabId>,
    },
    /// Puts a group with all its tabs in front of another tab, or at the end. The core always answers
    /// with [`UiEvent::TabsArranged`](crate::UiEvent::TabsArranged) while the group exists.
    MoveGroup {
        name: GroupName,
        before: Option<TabId>,
    },
    PinTab {
        id: TabId,
        pinned: bool,
    },
    /// Opens the same address once more, right of the tab.
    DuplicateTab {
        id: TabId,
    },
    /// Closes the other tabs of the window, except for pinned ones.
    CloseOtherTabs {
        id: TabId,
    },
    /// Closes the tabs right of this one, or below it at the side, except for pinned ones.
    CloseTabsAfter {
        id: TabId,
    },
    /// Brings back a closed tab, or the one that was closed last.
    ReopenTab {
        id: Option<ClosedTabId>,
    },
    /// The user is about to use the tab bar of this window, so nothing may move in it by itself.
    SetTabBarBusy {
        busy: bool,
    },
    /// Brings back what [`UiEvent::TabsTidied`](crate::UiEvent::TabsTidied) reported.
    ReturnTidiedTabs,
    /// Opens a menu of the tab bar at `anchor`, which can be a point.
    OpenTabMenu {
        topic: TabMenuTopic,
        anchor: Anchor,
    },
    /// Asks for the content of the open menu, about another topic if there is one. The answer is
    /// [`UiEvent::TabMenu`](crate::UiEvent::TabMenu).
    DescribeTabMenu {
        topic: Option<TabMenuTopic>,
    },
    /// Replaces the settings for tabs, like [`UiCommand::SetAppearance`].
    SetTabSettings {
        settings: TabSettings,
    },
    /// Gives the interface the keyboard focus, so that Escape can cancel the drag of a tab.
    /// Activating a tab gives it back to the page.
    FocusInterface,
    /// Loads what was typed into the address bar. The core decides between address and search.
    Navigate {
        id: TabId,
        input: AddressInput,
    },
    Back {
        id: TabId,
    },
    Forward {
        id: TabId,
    },
    Reload {
        id: TabId,
    },
    Stop {
        id: TabId,
    },
    /// Changes the size of the page. An open menu stays open.
    Zoom {
        id: TabId,
        step: ZoomStep,
    },
    ControlPage {
        id: TabId,
        action: PageAction,
    },
    /// The user chose an entry of the main menu, which closes.
    ChooseMainMenuEntry {
        entry: MainMenuEntry,
    },
    /// Opens the card with [`Tab::question`](crate::Tab::question) of the visible tab, or moves it along
    /// with its place.
    ShowQuestion {
        id: QuestionId,
        /// The part of the interface below which the card appears.
        place: Rect,
        /// Whether the card gets the keyboard, because the user asked for it.
        focus: bool,
    },
    /// Answers the question in the card.
    AnswerQuestion {
        id: QuestionId,
        allow: bool,
        /// Whether a permission stays decided after this visit.
        remember: bool,
    },
    Website {
        command: WebsiteCommand,
    },
    OpenSettings {
        #[serde(default)]
        place: SettingsPlace,
    },
    /// Opens the popup of an extension below its icon.
    ActivateExtension {
        id: ExtensionId,
        anchor: Anchor,
    },
    /// Switches an extension on or off that another program added, which also answers the question
    /// about it.
    SetExtensionEnabled {
        id: ExtensionId,
        enabled: bool,
    },
    /// Removes such an extension after the user confirmed it to the engine.
    RemoveExtension {
        id: ExtensionId,
    },
    /// Replaces the settings for extensions, like [`UiCommand::SetAppearance`].
    SetExtensionSettings {
        settings: ExtensionSettings,
    },
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseWindow,
    /// Replaces the appearance. The core stores it and reports it to every interface page.
    SetAppearance {
        appearance: Appearance,
    },
    /// Changes a setting of a module.
    SetModuleSetting {
        module: String,
        key: String,
        value: SettingValue,
    },
    /// The user pressed the button of a module, which concerns the visible tab, or a module opens
    /// the panel of the button.
    PressModuleButton {
        module: String,
        command: String,
        anchor: Anchor,
    },
    /// Shows or hides the button of a module in the toolbar.
    ShowModuleButton {
        module: String,
        command: String,
        shown: bool,
    },
    /// Returns all settings of a module to their defaults, and which of its buttons are shown.
    ResetModuleSettings {
        module: String,
    },
    /// Lets the user choose the file of an add-on. What is in it comes back as an
    /// [`AddOnOffer`](crate::AddOnOffer), and nothing is installed before the user agreed.
    ChooseAddOn,
    /// Installs the add-on of the offer with this number.
    AcceptAddOn {
        number: u32,
    },
    /// Forgets the add-on of the offer.
    DeclineAddOn {
        number: u32,
    },
    SetAddOnEnabled {
        id: String,
        enabled: bool,
    },
    /// Starts an add-on again that ended because of an error.
    RestartAddOn {
        id: String,
    },
    /// Removes an add-on with its data and settings.
    RemoveAddOn {
        id: String,
    },
    /// Asks for a [`Warning`](crate::Warning).
    DescribeWarning {
        id: WarningId,
    },
    /// Leaves the page with a warning, as the user should.
    LeaveWarning {
        id: WarningId,
    },
    /// Opens the website despite the warning.
    IgnoreWarning {
        id: WarningId,
    },
    /// Replaces the privacy settings, like [`UiCommand::SetAppearance`].
    SetPrivacy {
        privacy: Privacy,
    },
    /// Opens a menu below `anchor`.
    OpenMenu {
        menu: Menu,
        anchor: Anchor,
    },
    ControlDownload {
        id: DownloadId,
        action: DownloadAction,
    },
    /// Takes everything out of the list that needs nothing more. The files stay.
    ClearDownloads,
    /// Replaces the settings for downloads, like [`UiCommand::SetAppearance`].
    SetDownloadSettings {
        settings: DownloadSettings,
    },
    /// Lets the user choose the folder for downloads.
    ChooseDownloadFolder,
    /// Closes the window although its profile loses unfinished downloads with it.
    CancelDownloadsAndClose,
    /// Like [`UiCommand::RestartToUpdate`], although unfinished downloads are lost.
    CancelDownloadsAndRestart,
    Bookmarks {
        command: BookmarkCommand,
    },
    /// Comes from the find bar of this tab.
    Find {
        id: TabId,
        command: FindCommand,
    },
    /// Brings the last window of a profile to the front, or opens one. If the profile is locked, a
    /// small window asks for the password first.
    SwitchProfile {
        id: ProfileId,
    },
    /// Opens a locked profile, sent by the window that asks for its password. It shows the result as
    /// the next [`ProfileStep`](crate::ProfileStep).
    UnlockProfile {
        id: ProfileId,
        password: Password,
    },
    /// Tries again to bring the files of a profile to their place, sent by the window that tells that
    /// they are not. Then the profile opens, or the result is the next
    /// [`ProfileStep`](crate::ProfileStep).
    RecoverProfile {
        id: ProfileId,
    },
    /// Returns from the question about a profile to the list of all.
    LeaveQuestion,
    /// Brings the last guest window to the front, or opens one.
    OpenGuestWindow,
    /// Creates a profile and opens a window for it. With a password, the answer is a
    /// [`UiEvent::PasswordAnswered`](crate::UiEvent::PasswordAnswered).
    CreateProfile {
        look: ProfileLook,
        password: Option<Password>,
    },
    ChangeProfile {
        id: ProfileId,
        look: ProfileLook,
    },
    /// Encrypts a profile with a new password. The answer is a
    /// [`UiEvent::PasswordAnswered`](crate::UiEvent::PasswordAnswered). After that, the windows of the
    /// profile close, a small window shows the progress, and they open again with their tabs.
    ProtectProfile {
        id: ProfileId,
        password: Password,
    },
    /// Replaces a password, with the same answer. The profile stays open.
    ChangePassword {
        id: ProfileId,
        current: Password,
        new: Password,
    },
    /// Makes a profile readable again, like [`UiCommand::ProtectProfile`].
    UnprotectProfile {
        id: ProfileId,
        current: Password,
    },
    /// Closes the windows of a profile without asking their pages and removes all of its data. The
    /// interface has asked the user before. The last profile always stays.
    DeleteProfile {
        id: ProfileId,
    },
    /// Replaces the options for profiles, like [`UiCommand::SetAppearance`].
    SetProfileOptions {
        options: ProfileOptions,
    },
    /// Replaces the settings for updates, like [`UiCommand::SetAppearance`].
    SetUpdateSettings {
        settings: UpdateSettings,
    },
    /// Looks for a new version now.
    CheckForUpdate,
    /// Downloads the new version now.
    InstallUpdate,
    /// Closes all windows and starts the new version. A page can keep its tab open, and Meow with it.
    RestartToUpdate,
}
