use serde::{Deserialize, Serialize};

use crate::{
    Account, AccountMenu, AddOn, AddOnInstallation, AppOffer, Appearance, BookmarkBar,
    BookmarkMenu, BookmarkMenuTopic, BrowserState, DecidedWebsite, DefaultBrowser, Download,
    DownloadSettings, DragImage, ExtensionAction, ExtensionSettings, ExternalExtension, FindBar,
    FindResult, HistoryList, ImportResult, IncomingTab, InstalledApp, Menu, ModuleButton,
    ModuleSettings, OtherProfile, PageAddress, PageSteps, PasswordAction, PasswordProblem, Point,
    Privacy, ProfileChoice, Profiles, SearchSettings, ShortcutGroup, ShortcutProblem, ShownMenu,
    SuggestionList, Tab, TabId, TabMenu, TabPlace, TabSettings, TimeSpan, Updates, Warning,
    WarningId, WebsiteDetails, WindowState,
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
    /// Another tab is visible. This one and the one before it were last used `at` this time, in
    /// milliseconds since 1970.
    TabActivated {
        id: TabId,
        #[cfg_attr(test, ts(type = "number"))]
        at: u64,
    },
    /// All tabs of the window in their new order, with their groups.
    TabsArranged {
        tabs: Vec<TabPlace>,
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
    /// A tab from another window is over the interface of this one, or not any more.
    TabIncoming {
        tab: Option<IncomingTab>,
    },
    DragImage {
        image: Box<DragImage>,
    },
    WindowChanged {
        window: WindowState,
    },
    /// A right click on a part that moves the window. The page does not hear of it otherwise.
    TitleBarClicked {
        pointer: Point,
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
    SearchSettingsChanged {
        settings: SearchSettings,
    },
    ShortcutsChanged {
        groups: Vec<ShortcutGroup>,
    },
    /// What the user pressed after [`ShortcutCommand::Record`](crate::ShortcutCommand::Record).
    ShortcutPressed {
        keys: String,
        problem: Option<ShortcutProblem>,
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
    DefaultBrowserChanged {
        browser: DefaultBrowser,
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
    /// Another page is visible, or it became a bookmark or is none any more.
    PageSavedChanged {
        saved: bool,
    },
    BookmarkBarChanged {
        bar: BookmarkBar,
    },
    /// The answer to [`BookmarkCommand::DescribeMenu`](crate::BookmarkCommand::DescribeMenu), for the
    /// open menu only. It comes again after every change.
    BookmarkMenu {
        menu: Box<BookmarkMenu>,
    },
    /// Something else than a click on its button opens the menu with all bookmarks. The interface knows
    /// where that is and answers with
    /// [`BookmarkCommand::OpenMenu`](crate::BookmarkCommand::OpenMenu).
    BookmarkMenuRequested {
        topic: BookmarkMenuTopic,
    },
    /// The answer to [`UiCommand::DescribeSteps`](crate::UiCommand::DescribeSteps), for the open menu only.
    /// It can come again with more icons.
    PageSteps {
        steps: Box<PageSteps>,
    },
    /// Which menu is open now, so that its button stands out.
    MenuShown {
        menu: Option<ShownMenu>,
    },
    /// The answer to [`HistoryCommand::Find`](crate::HistoryCommand::Find), only for the page with the
    /// history.
    HistoryFound {
        list: HistoryList,
    },
    /// Something in the history of the profile is gone, or a tab closed or came back.
    HistoryChanged,
    /// The answer to [`SuggestionCommand::Find`](crate::SuggestionCommand::Find), only for the address bar and
    /// its list. It can come again with more entries at the end.
    Suggestions {
        list: Box<SuggestionList>,
    },
    /// The address bar highlights a suggestion, or the text itself.
    SuggestionSelected {
        index: Option<u32>,
    },
    /// Something from the list opens, so the text in the address bar is done.
    SuggestionChosen,
    /// How many different pages were visited in this time.
    VisitedPagesCounted {
        span: TimeSpan,
        count: u32,
    },
    CacheMeasured {
        #[cfg_attr(test, ts(type = "number"))]
        size_bytes: u64,
    },
    /// The answer to [`BrowsingDataCommand::Clear`](crate::BrowsingDataCommand::Clear).
    BrowsingDataCleared {
        /// Whether everything is gone that the user chose.
        is_complete: bool,
    },
    /// The answer to [`ImportCommand::FindBrowsers`](crate::ImportCommand::FindBrowsers). Profiles of the
    /// same browser stand together, and the one that was used last comes first.
    OtherProfilesFound {
        profiles: Vec<OtherProfile>,
    },
    /// The name of the file with passwords. None if the user has not chosen any.
    PasswordFileChosen {
        name: Option<String>,
    },
    /// The answer to [`ImportCommand::Start`](crate::ImportCommand::Start).
    ImportFinished {
        result: ImportResult,
    },
    /// The answer to [`WebsiteCommand::Describe`](crate::WebsiteCommand::Describe).
    Website {
        details: Box<WebsiteDetails>,
    },
    /// The answer to [`AccountCommand::Describe`](crate::AccountCommand::Describe), for the open menu only.
    /// It comes again after every change. None if the visible page cannot have several accounts, for
    /// example in a private window.
    Accounts {
        menu: Option<Box<AccountMenu>>,
    },
    /// The tab could not change to this account and keeps the one it had.
    AccountSwitchFailed {
        tab: TabId,
        account: Account,
    },
    /// The answer to [`WebsiteCommand::List`](crate::WebsiteCommand::List), in the order of their names.
    DecidedWebsites {
        websites: Vec<DecidedWebsite>,
    },
    /// The answer to [`AppCommand::DescribeOffer`](crate::AppCommand::DescribeOffer).
    AppOffered {
        offer: AppOffer,
    },
    /// The answer to [`AppCommand::List`](crate::AppCommand::List), in the order of their names.
    Apps {
        apps: Vec<InstalledApp>,
    },
    /// The answer to [`FindCommand::Describe`](crate::FindCommand::Describe) and sent whenever
    /// the user types before the bar has the keyboard focus.
    FindBar {
        bar: Box<FindBar>,
    },
    /// The page of this tab answered the search, or has no answer any more.
    FindResultChanged {
        id: TabId,
        result: Option<FindResult>,
    },
    /// The user asked for the find bar of this tab again. It selects its text.
    FindBarFocused {
        id: TabId,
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
