//! What the engine reports to the core.

use std::{fmt, path::Path};

use meow_module_api::{
    navigation::Warning, network::FetchResult, pages::ScriptResult, ui::PageMessage,
};
use meow_ui_protocol::{BlockedPopup, BrowserAction, Imported};

use super::{
    ClickTarget, DialogId, DialogRequest, DownloadReport, MenuChoice, MenuEntry, NavigationStep,
    NewTab, PageFailure, PermissionRequest, PermissionRequestId, TabChange, WebsiteData, WindowId,
};
use crate::{
    AppIcons, Extension, ExtensionId, FindCommand, FindResult, KeyPress, KeyUse, Point, ProfileId,
    TabId, WindowPlace, WindowState, address,
};

/// Receives the events of an [`Engine`](crate::Engine) on the UI thread.
pub trait EventHandler {
    fn handle(&mut self, event: EngineEvent);
    /// Who gets a combination. If that is Meow, a [`WindowEvent::Shortcut`] follows.
    fn key_use(&self, window: WindowId, key: KeyPress) -> KeyUse;
    /// The combination for something that the browser does, if this tab has one.
    fn key_of(&self, tab: TabId, action: BrowserAction) -> Option<KeyPress>;
    /// What modules add to the context menu that opens in a tab.
    fn page_menu(&self, tab: TabId, target: &ClickTarget) -> Vec<MenuEntry>;
    /// What the entry for a [`TabEvent::SearchRequested`] in this menu is called.
    fn search_title(&self, tab: TabId, selection: &str) -> Option<String>;
    /// What the entry for a [`PagePlace::PrivateWindow`] in this menu is called. None hides it.
    fn private_link_title(&self, tab: TabId) -> Option<&'static str>;
    /// The window for what the page of a tab opens. That is another one for an installed website, and may
    /// have to open first. None if the tab is gone.
    fn window_for_tabs(&mut self, opener: TabId) -> Option<WindowId>;
    /// Whether a link that the user clicked on this page leads away from the website of the account in the
    /// tab. It opens in another tab then, beside the accounts.
    fn leaves_account(&self, tab: TabId, page: &str, address: &str) -> bool;
}

/// Something that happened in the engine.
#[derive(Debug, PartialEq)]
pub enum EngineEvent {
    Profile {
        profile: ProfileId,
        event: ProfileEvent,
    },
    Window {
        window: WindowId,
        event: WindowEvent,
    },
    Tab {
        tab: TabId,
        event: TabEvent,
    },
    /// The user started Meow again.
    Relaunched(Arguments),
    /// Another thread called [`Engine::application_waker`](crate::Engine::application_waker).
    Woken,
}

/// The arguments of a start, without the program itself. Files among them have become addresses.
#[derive(Clone, PartialEq, Eq)]
pub struct Arguments(pub(crate) Vec<String>);

impl Arguments {
    /// `folder` is where the program was started. Looks for files there, so a running Meow must not
    /// call it on the UI thread.
    pub fn new(arguments: impl IntoIterator<Item = String>, folder: &Path) -> Self {
        let arguments = arguments.into_iter();
        Self(
            arguments
                .map(|argument| address::of_argument(&argument, folder).unwrap_or(argument))
                .collect(),
        )
    }
}

/// Where a page opens that does not replace the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PagePlace {
    Tab {
        foreground: bool,
    },
    Window,
    /// A window whose pages leave nothing in the profile.
    PrivateWindow,
}

/// Something that concerns a whole profile.
#[derive(PartialEq)]
pub enum ProfileEvent {
    /// Windows and tabs can be opened now.
    Ready,
    /// Something without a window of Meow, such as an extension, wants to open an address, or the new
    /// tab page if it names none.
    PageRequested {
        address: String,
        place: PagePlace,
    },
    /// All installed extensions, whenever something about them changed.
    ExtensionsChanged(Vec<Extension>),
    ExtensionChangeFailed(ExtensionId),
    /// Another thread called [`Engine::waker`](crate::Engine::waker).
    Woken,
    /// The answer to [`Engine::await_release`](crate::Engine::await_release).
    Released {
        /// Whether something still uses the files after a long time.
        is_in_use: bool,
    },
    /// The time of [`Engine::remind`](crate::Engine::remind) is over.
    Reminded(Reminder),
    FetchFinished(FetchResult),
    ScriptFinished(ScriptResult),
    /// A download began or changed. The engine reports progress at most twice a second.
    Download(DownloadReport),
    /// The answer to [`Engine::clear_data`](crate::Engine::clear_data).
    DataCleared {
        is_complete: bool,
    },
    /// The answer to [`Engine::measure_cache`](crate::Engine::measure_cache).
    CacheMeasured {
        size_bytes: u64,
    },
    /// The answer to [`Engine::import_passwords`](crate::Engine::import_passwords).
    PasswordsImported(Imported),
    /// Where files are saved from now on.
    DownloadFolder(String),
    /// The answer to [`AccountStorage::read_accounts`](crate::AccountStorage::read_accounts), or none if that
    /// failed.
    AccountsRead(Option<Vec<WebsiteData>>),
    /// The answer to [`AccountStorage::replace_accounts`](crate::AccountStorage::replace_accounts). If that
    /// failed, nobody knows what the second storage contains.
    AccountsReplaced {
        succeeded: bool,
    },
    /// The second storage ended on its own.
    AccountsLost,
}

/// What the core wants to do later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reminder {
    SaveTabs,
    /// How far the conversion of a profile is.
    ShowProgress,
    LoadPinnedTabs,
    SaveAccounts,
    /// Whether this step of a change of accounts still runs.
    AccountStep(u32),
    /// Others stop waiting for the page of this tab.
    LoadsTooLong(TabId),
}

/// Something that concerns one window.
#[derive(PartialEq)]
pub enum WindowEvent {
    /// A page of the interface sent this message.
    InterfaceMessage(String),
    /// Opens an address without a connection to the page that wants it, or the new tab page if there is
    /// none.
    PageRequested {
        address: String,
        place: PagePlace,
        /// The tab whose page wants it.
        source: Option<TabId>,
    },
    /// The panel of a module sent something to it.
    PanelMessage {
        address: String,
        json: String,
    },
    /// A key combination that that Meow uses, see [`EventHandler::key_use`].
    Shortcut {
        key: KeyPress,
        /// Whether the user held the key down for a while already.
        is_repeated: bool,
    },
    Changed(WindowState),
    /// The user moved the visible window or changed its size.
    Placed(WindowPlace),
    /// Whether something is visible now below a button: a menu, a panel or the popup of an extension.
    PopupChanged {
        is_open: bool,
    },
    /// A right click on a part of the interface that moves the window. The interface does not hear of it
    /// otherwise.
    TitleBarClicked(Point),
    /// The user wants to close the window by other means than the interface.
    CloseRequested,
    /// The window and all of its tabs are gone.
    Closed,
}

/// Where a search takes the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindStep {
    /// The page stays where it is.
    Stay,
    Next,
    Previous,
}

/// Something that concerns one tab.
#[derive(PartialEq)]
pub enum TabEvent {
    /// The page opened a tab that already exists in the engine.
    Opened(NewTab),
    Closed,
    /// Chromium itself brought the tab to the front, for example for an extension.
    Shown,
    /// The page has ended after [`AccountStorage::unload_tab`](crate::AccountStorage::unload_tab), or could not
    /// open because the second storage is gone.
    Unloaded,
    /// The answer to [`Engine::ask_if_unused`](crate::Engine::ask_if_unused).
    UseKnown {
        /// Something plays or records, a download runs, the user started to fill something in, or
        /// nobody can tell.
        is_used: bool,
    },
    /// The page wants to ask the user before it goes, so the tab stays.
    Kept,
    /// The page of the tab ended after [`Engine::sleep_tab`](crate::Engine::sleep_tab).
    FellAsleep,
    Changed(TabChange),
    /// The page begins to load, changes or ends loading.
    Navigation(NavigationStep),
    /// An error or a warning took the place of the page. It has no content before
    /// [`Engine::show_error_page`](crate::Engine::show_error_page).
    PageFailed(PageFailure),
    /// The user does not want to open the page that failed.
    ErrorPageLeft,
    /// [`WebHooks::on_navigation`](crate::WebHooks::on_navigation) kept this page from opening. The
    /// tab still shows the previous one.
    PageBlocked {
        address: String,
        warning: Warning,
    },
    /// A page wants to open an address that belongs to another program, for example to write a mail. It
    /// stays as it is.
    ProgramRequested {
        address: String,
        /// The page or the frame that wants it.
        page: String,
        /// Whether the user clicked for it.
        is_clicked: bool,
    },
    /// A page wants to do something that needs the consent of the user.
    PermissionRequested(PermissionRequest),
    /// The page does not wait for the answer any more, or already has it.
    PermissionWithdrawn(PermissionRequestId),
    /// The page or its server waits for the user.
    DialogRequested(DialogRequest),
    /// Nothing waits for that any more.
    DialogWithdrawn(DialogId),
    /// The page wanted to open a window without a click.
    PopupBlocked(BlockedPopup),
    /// The page has loaded and names a web app manifest. Both addresses come from the page.
    ManifestFound {
        page: String,
        manifest: String,
    },
    /// The answer to [`Engine::load_app_icons`](crate::Engine::load_app_icons), empty if there is none.
    AppIcons(AppIcons),
    /// It was opened for an address that turned out to be a download, so it stays empty.
    OnlyDownloaded,
    /// An isolated script sent something to its module.
    PageMessage {
        module: String,
        message: PageMessage,
    },
    /// The user chose one of the entries from [`EventHandler::page_menu`].
    MenuChosen {
        choice: MenuChoice,
        target: ClickTarget,
    },
    /// The user wants to search for something from the page.
    SearchRequested {
        terms: String,
    },
    /// The user wants to search the page, or to go on with the last search.
    FindRequested(FindStep),
    /// The user typed something for the find bar before it had the keyboard focus.
    FindTyped(FindCommand),
    /// The page answered a search. While it still counts, more answers follow.
    FindResult(FindResult),
    /// The own page of a module sent something to it.
    ModulePageMessage {
        address: String,
        json: String,
    },
}

// `Debug` leaves out addresses, titles and messages, which must never reach a log.

impl fmt::Debug for Arguments {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Arguments")
    }
}

impl fmt::Debug for ProfileEvent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Ready => "Ready",
            Self::PageRequested { .. } => "PageRequested",
            Self::ExtensionsChanged(_) => "ExtensionsChanged",
            Self::ExtensionChangeFailed(_) => "ExtensionChangeFailed",
            Self::Woken => "Woken",
            Self::Released { .. } => "Released",
            Self::Reminded(_) => "Reminded",
            Self::FetchFinished(_) => "FetchFinished",
            Self::ScriptFinished(_) => "ScriptFinished",
            Self::Download(_) => "Download",
            Self::DataCleared { .. } => "DataCleared",
            Self::CacheMeasured { .. } => "CacheMeasured",
            Self::PasswordsImported(_) => "PasswordsImported",
            Self::DownloadFolder(_) => "DownloadFolder",
            Self::AccountsRead(_) => "AccountsRead",
            Self::AccountsReplaced { .. } => "AccountsReplaced",
            Self::AccountsLost => "AccountsLost",
        })
    }
}

impl fmt::Debug for WindowEvent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InterfaceMessage(_) => "InterfaceMessage",
            Self::PageRequested { .. } => "PageRequested",
            Self::PanelMessage { .. } => "PanelMessage",
            Self::Shortcut { .. } => "Shortcut",
            Self::Changed(_) => "Changed",
            Self::Placed(_) => "Placed",
            Self::PopupChanged { .. } => "PopupChanged",
            Self::TitleBarClicked(_) => "TitleBarClicked",
            Self::CloseRequested => "CloseRequested",
            Self::Closed => "Closed",
        })
    }
}

impl fmt::Debug for TabEvent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Opened(_) => "Opened",
            Self::Closed => "Closed",
            Self::Shown => "Shown",
            Self::Unloaded => "Unloaded",
            Self::UseKnown { .. } => "UseKnown",
            Self::Kept => "Kept",
            Self::FellAsleep => "FellAsleep",
            Self::Changed(_) => "Changed",
            Self::Navigation(_) => "Navigation",
            Self::OnlyDownloaded => "OnlyDownloaded",
            Self::ProgramRequested { .. } => "ProgramRequested",
            Self::PermissionRequested(_) => "PermissionRequested",
            Self::PermissionWithdrawn(_) => "PermissionWithdrawn",
            Self::DialogRequested(_) => "DialogRequested",
            Self::DialogWithdrawn(_) => "DialogWithdrawn",
            Self::PopupBlocked(_) => "PopupBlocked",
            Self::PageFailed(_) => "PageFailed",
            Self::ErrorPageLeft => "ErrorPageLeft",
            Self::ManifestFound { .. } => "ManifestFound",
            Self::AppIcons(_) => "AppIcons",
            Self::PageBlocked { .. } => "PageBlocked",
            Self::PageMessage { .. } => "PageMessage",
            Self::MenuChosen { .. } => "MenuChosen",
            Self::FindRequested(_) => "FindRequested",
            Self::FindTyped(_) => "FindTyped",
            Self::FindResult(_) => "FindResult",
            Self::ModulePageMessage { .. } => "ModulePageMessage",
            Self::SearchRequested { .. } => "SearchRequested",
        })
    }
}
