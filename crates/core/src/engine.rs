//! What the core needs from a browser engine.

mod accounts;
mod dialog;
mod download;
mod drag;
mod event;
mod menu;
mod page;
mod permission;
mod tab_page;
mod tool;

use std::{
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use meow_files::Files;
use meow_module_api::{
    UrlPattern,
    network::{FetchId, FetchRequest},
    pages::{ScriptRun, ScriptRunId, StyleId},
    tabs::Timestamp,
};

pub use self::{
    accounts::{AccountStorage, Domain, Extent, Storage, WebsiteData},
    dialog::{DialogId, DialogKind, DialogRequest},
    download::{DownloadReport, DownloadRequest, DownloadStatus},
    drag::{DragImage, PointerSpot, TabMover},
    event::{
        Arguments, EngineEvent, EventHandler, FindStep, PagePlace, ProfileEvent, Reminder,
        TabEvent, WindowEvent,
    },
    menu::{ClickTarget, MediaKind, MenuAction, MenuChoice, MenuEntry},
    page::{NavigationStep, NewTab, PageFailure, TabChange},
    permission::{PermissionRequest, PermissionRequestId, PermissionSite},
    tab_page::{TabPage, TabPages},
    tool::EngineTool,
};
use crate::{
    Anchor, AppId, Backdrop, BrowsingData, Certificate, ConnectionPrivacy, DownloadId,
    DownloadSettings, ExtensionId, Kept, Menu, OwnPages, PageAction, Permission, PopupId,
    ProfileId, QuestionAnswer, Rect, SitePermission, TabId, TimeSpan, WebHooks, WebsitePrivacy,
    WindowId, WindowPlace, ZoomStep,
};

/// The websites that a module may work on.
pub type Sites = Arc<[UrlPattern]>;

/// Shows web pages and the interface. All methods are called on the UI thread and return at once.
/// Results arrive as an [`EngineEvent`], never from inside the call.
///
/// A profile has windows, and a window has tabs. Profiles share nothing but the process.
pub trait Engine: TabMover + AccountStorage {
    /// Prepares a profile. It can be used once [`ProfileEvent::Ready`] arrives.
    fn open_profile(&self, profile: NewProfile);
    /// Gives up a profile whose windows are gone and closes its files. The engine ends with the last
    /// one.
    fn close_profile(&self, profile: ProfileId);
    /// Waits until the files of a closed profile in this folder are closed as well. It ends with a
    /// [`ProfileEvent::Released`]. The profile must not open again before that. Until
    /// [`Engine::end_release`], the engine cannot create anything where the profile belongs.
    fn await_release(&self, profile: ProfileId, folder: &Path);
    /// The profile is in its place again.
    fn end_release(&self, folder: &Path);
    /// Whether the files of the profile in this folder stay open until the engine ends.
    fn keeps_open(&self, folder: &Path) -> bool;
    /// Whether this system can encrypt profiles. All others can still be used if not.
    fn can_protect_profiles(&self) -> bool;
    /// How the windows look where no page has drawn yet. Called before the first window opens.
    fn set_backdrop(&self, profile: ProfileId, backdrop: Backdrop);
    /// Protects pages that load from now on. Called before the first tab opens.
    fn set_website_privacy(&self, profile: ProfileId, privacy: &WebsitePrivacy);
    /// Applies to all profiles.
    fn set_connection_privacy(&self, privacy: &ConnectionPrivacy);
    /// Returns a function for other threads. Each call leads to a [`ProfileEvent::Woken`].
    fn waker(&self, profile: ProfileId) -> Box<dyn Fn() + Send + Sync>;
    /// Like [`Engine::waker`] for what belongs to no profile. It leads to an [`EngineEvent::Woken`].
    fn application_waker(&self) -> Box<dyn Fn() + Send + Sync>;
    /// Leads to a [`ProfileEvent::Reminded`] after this time.
    fn remind(&self, profile: ProfileId, reminder: Reminder, delay: Duration);
    /// The result of [`WebHooks::isolated_scripts`] is another one. Pages change with their next load.
    fn update_isolated_scripts(&self, profile: ProfileId);
    /// Only for what the user decided. It ends with a [`ProfileEvent::ExtensionsChanged`] or a
    /// [`ProfileEvent::ExtensionChangeFailed`].
    fn set_extension_enabled(&self, profile: ProfileId, extension: &ExtensionId, enabled: bool);
    /// Sends a request without cookies, which redirects may only lead to these websites. It ends with a
    /// [`ProfileEvent::FetchFinished`].
    ///
    /// `kept` grows with the answer. If it cannot, the request ends with
    /// [`ErrorKind::LimitExceeded`](meow_module_api::ErrorKind::LimitExceeded).
    fn fetch(
        &self,
        profile: ProfileId,
        id: FetchId,
        request: FetchRequest,
        sites: Sites,
        kept: Kept,
    );
    fn cancel_fetch(&self, profile: ProfileId, id: FetchId);
    /// Applies to downloads that begin from now on. It ends with a [`ProfileEvent::DownloadFolder`].
    fn set_download_settings(&self, profile: ProfileId, settings: &DownloadSettings);
    /// Changes a download. The effect comes back as a [`ProfileEvent::Download`].
    fn control_download(&self, profile: ProfileId, id: DownloadId, request: DownloadRequest);

    /// Clears what Chromium itself remembers of this time in the profile of a window. It ends with a
    /// [`ProfileEvent::DataCleared`]. Only for stored profiles.
    fn clear_data(&self, window: WindowId, span: TimeSpan, data: BrowsingData);
    /// Makes Chromium forget that a page was visited on the day of this time.
    fn forget_visits(&self, profile: ProfileId, address: &str, day: Timestamp);
    /// Ends with a [`ProfileEvent::CacheMeasured`] if the profile stores such files.
    fn measure_cache(&self, profile: ProfileId);

    /// Adds the passwords in a file that another browser wrote, and changes none that are there. It ends with
    /// a [`ProfileEvent::PasswordsImported`]. Only for stored profiles.
    fn import_passwords(&self, profile: ProfileId, file: &Path);

    /// Creates a hidden window together with the interface. Without a place, the engine chooses one.
    fn open_window(
        &self,
        profile: ProfileId,
        content: WindowContent,
        place: Option<WindowPlace>,
    ) -> WindowId;
    /// Shows the window for the first time.
    fn show_window(&self, window: WindowId);
    /// Brings a visible window to the front.
    fn focus_window(&self, window: WindowId);
    fn minimize_window(&self, window: WindowId);
    fn toggle_maximize_window(&self, window: WindowId);
    /// Closes every tab and then the window. It is gone once [`WindowEvent::Closed`] arrives.
    fn close_window(&self, window: WindowId);
    /// Like [`Engine::close_window`], but no page can keep its tab open.
    fn discard_window(&self, window: WindowId);
    /// Reserves space at the edges of the window for the interface. Pages use the rest.
    fn set_page_insets(&self, window: WindowId, insets: Insets);
    /// Gives the interface the keyboard focus.
    fn focus_interface(&self, window: WindowId);
    /// Sends a message to every page of the interface in this window.
    fn send_to_interface(&self, window: WindowId, message: &str);
    /// Sends a message only to the tabs of this window that show the page of the interface at `address`.
    fn send_to_page(&self, window: WindowId, address: &str, message: &str);
    /// Sends a message only to the menu that is open in this window.
    fn send_to_menu(&self, window: WindowId, message: &str);
    /// Controls the window with the suggestions of the address bar. It never gets the keyboard focus.
    fn control_suggestions(&self, window: WindowId, action: SuggestionWindow);
    /// Opens the popup of an extension below `anchor`, or closes it as [`Anchor::pressed_at`] says.
    fn open_extension_popup(&self, window: WindowId, extension: &ExtensionId, anchor: Anchor);
    /// Opens the page of the interface with this menu in the same way.
    fn open_menu(&self, window: WindowId, menu: Menu, anchor: Anchor);
    /// Opens such a page below `place`, or moves it there if it is open. It stays until
    /// [`Engine::close_popup`] and gets the keyboard focus only with `focus`.
    fn show_card(&self, window: WindowId, card: Menu, place: Rect, focus: bool);
    /// Opens the page of a module in the same way as a menu.
    fn open_panel(&self, window: WindowId, address: &str, anchor: Anchor);
    /// Sends a message to a page of this module, unless something else is there by now. `kept` is dropped once
    /// the page has it.
    fn send_to_module_page(&self, place: ModulePlace, module: &str, message: &str, kept: Arc<Kept>);
    /// Closes the popup of an extension, the menu or the panel, if one is open.
    fn close_popup(&self, window: WindowId);
    /// Like [`Engine::set_extension_enabled`], but the engine first asks the user in this window to
    /// confirm it. Nothing happens if the user does not.
    fn remove_extension(&self, window: WindowId, extension: &ExtensionId);

    /// Returns an identifier that no tab has yet. The engine also needs some for tabs that pages open.
    fn next_tab_id(&self) -> TabId;
    /// Loads the page of a tab. It stays hidden until [`Engine::show_tab`]. If the second storage is gone,
    /// [`TabEvent::Unloaded`] and [`ProfileEvent::AccountsLost`] follow instead.
    fn open_tab(&self, tab: TabId, window: WindowId, address: &str, storage: Storage);
    /// Asks the page to close. The tab is gone once [`TabEvent::Closed`] arrives, which never
    /// happens if the user decides to stay on the page.
    fn close_tab(&self, tab: TabId);
    /// Shows this tab instead of the current one of its window and gives it the keyboard focus.
    fn show_tab(&self, tab: TabId);
    fn navigate(&self, tab: TabId, address: &str);
    fn go_back(&self, tab: TabId);
    fn go_forward(&self, tab: TabId);
    fn tab_pages(&self, tab: TabId) -> TabPages;
    /// Shows the page at this position of [`Engine::tab_pages`] again.
    fn go_to_page(&self, tab: TabId, position: u32);
    fn reload(&self, tab: TabId);
    /// Loads the page again unless the user started to fill something in, or nobody can tell. The page
    /// asks nothing.
    fn reload_unless_edited(&self, tab: TabId);
    /// Finds out whether a tab can go without a loss. It ends with a [`TabEvent::UseKnown`].
    fn ask_if_unused(&self, tab: TabId);
    /// Closes the tab, but the page asks nothing. It ends with [`TabEvent::Closed`] or
    /// [`TabEvent::Kept`].
    fn close_quietly(&self, tab: TabId);
    /// Ends the page of a hidden tab, which keeps its history and loads again once it is shown. It ends with
    /// a [`TabEvent::FellAsleep`] if that worked.
    fn sleep_tab(&self, tab: TabId);
    fn stop(&self, tab: TabId);
    /// Loads an icon in all sizes that the system shows. It always ends with a [`TabEvent::AppIcons`].
    fn load_app_icons(&self, tab: TabId, address: &str);
    /// Answers a [`TabEvent::PermissionRequested`], unless the page is gone by now. The engine keeps the
    /// answer for the website if the request says so.
    fn answer_permission(&self, tab: TabId, request: PermissionRequestId, allow: bool);
    /// Answers a [`TabEvent::DialogRequested`], unless nothing waits for it by now.
    fn answer_dialog(&self, tab: TabId, dialog: DialogId, answer: &QuestionAnswer);
    /// Lets the website ask for these permissions again.
    fn forget_permissions(
        &self,
        profile: ProfileId,
        site: &PermissionSite,
        permissions: &[Permission],
    );
    /// Decides a permission for good, or lets the website ask again.
    fn decide_permission(
        &self,
        profile: ProfileId,
        site: &PermissionSite,
        permission: SitePermission,
    );
    /// What is decided for the website of this page. Everything else has its default.
    fn permissions(&self, id: ProfileId, storage: Storage, page: &str) -> Vec<SitePermission>;
    /// The same for all websites, unless the profile is temporary.
    fn decided_permissions(&self, profile: ProfileId) -> Vec<(PermissionSite, SitePermission)>;
    /// Shows this [`ErrorPage`](meow_ui_protocol::ErrorPage) as JSON in the place of the page that failed,
    /// unless something else is there by now.
    fn show_error_page(&self, tab: TabId, page: &str);
    /// Gives a document that a module shows these colours and this language, see
    /// [`WebHooks::view`](crate::WebHooks::view). Nothing happens to other pages.
    fn change_view(&self, tab: TabId, look: &str);
    /// Who vouches for the page of a tab.
    fn certificate(&self, tab: TabId) -> Option<Certificate>;
    /// Opens the window of a [`TabEvent::PopupBlocked`], connected to the page if that is still there.
    fn open_blocked_popup(&self, tab: TabId, popup: PopupId);
    /// Creates the hidden find bar of a tab, which is a page of the interface. Until that has the keyboard
    /// focus, everything the user types arrives as a [`TabEvent::FindTyped`]. It replaces this text.
    fn open_find_bar(&self, tab: TabId, text: &str);
    /// Shows the bar above the page in this size, or smaller if the page is narrow.
    fn show_find_bar(&self, tab: TabId, width: f64, height: f64);
    /// Gives the keyboard focus to the bar if it is visible.
    fn focus_find_bar(&self, tab: TabId);
    /// Removes the bar and ends the search. If the bar had the keyboard focus, the page gets it.
    fn close_find_bar(&self, tab: TabId);
    /// Marks all matches on the page. The results arrive as a [`TabEvent::FindResult`].
    fn find(&self, tab: TabId, text: &str, step: FindStep);
    /// Removes the marks of the search.
    fn stop_finding(&self, tab: TabId);
    /// Changes the size of the page. The effect comes back as a [`TabChange::Zoom`].
    fn zoom(&self, tab: TabId, step: ZoomStep);
    /// The effect comes back as a [`TabChange::Muted`] or a [`TabChange::Responding`].
    fn control_page(&self, tab: TabId, action: PageAction);
    /// Opens a tool for the page of a visible tab, or beside it.
    fn open_tool(&self, tab: TabId, tool: EngineTool);
    /// Saves an address as a file, with the logins of the profile the tab belongs to.
    fn download(&self, tab: TabId, address: &str);
    /// Does something for a module in the page of a tab, unless the tab shows none of these websites by then.
    /// `kept` is dropped once that is done.
    fn run_in_page(&self, tab: TabId, module: &str, sites: Sites, command: PageCommand, kept: Kept);
}

/// What the interface shows in a new window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowContent {
    /// Tabs, the address bar and pages.
    Browser,
    /// Questions about profiles, in a small window without tabs.
    ProfileChoice,
    /// The single page of an installed website, without tabs.
    App(Box<AppWindow>),
}

/// An installed website with its own window, which the system shows as a program of its own. `Debug` hides
/// which one it is.
#[derive(Clone, PartialEq, Eq)]
pub struct AppWindow {
    pub id: AppId,
    pub profile: ProfileId,
    /// See [`AppEntry::title`](crate::AppEntry::title).
    pub title: String,
    /// Links that lead away from this website open in a tab.
    pub address: String,
    /// As a `data:` address.
    pub icon: Option<String>,
}

impl fmt::Debug for AppWindow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AppWindow")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// What happens to the window with the suggestions, which shows a page of the interface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SuggestionWindow {
    /// Loads the page, so that it can appear at once.
    Prepare,
    /// Shows it below `place` with the same width and this height, or adapts it. Loads the page if necessary.
    Show {
        place: Rect,
        height: f64,
    },
    Hide,
}

/// What the engine needs to know about a profile.
#[expect(missing_debug_implementations, reason = "the hooks belong to modules")]
pub struct NewProfile {
    pub id: ProfileId,
    /// None for a temporary profile, which leaves nothing on the disk.
    pub folders: Option<EngineFolders>,
    /// Apply to every page from the beginning.
    pub hooks: Arc<WebHooks>,
    /// Answers for the addresses of modules.
    pub own_pages: Arc<OwnPages>,
}

/// The folders of a stored profile.
#[derive(Debug, Clone)]
pub struct EngineFolders {
    /// Where Chrome stores cookies, extensions and everything else. If the profile is protected, there
    /// is no such folder, and the engine has to lead Chrome to `files`.
    pub data: PathBuf,
    /// The content of `data`.
    pub files: Files,
    /// For files of Meow, which Chrome does not know. A part of `files`.
    pub own: Files,
}

/// Where a module shows a page of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulePlace {
    Tab(TabId),
    /// Below the toolbar of this window.
    Panel(WindowId),
}

/// What a module does in the page of a tab.
#[expect(
    missing_debug_implementations,
    reason = "scripts and messages must not be printed"
)]
pub enum PageCommand {
    /// Ends with an [`ProfileEvent::ScriptFinished`].
    Run {
        id: ScriptRunId,
        run: ScriptRun,
    },
    InsertStyle {
        id: StyleId,
        css: String,
    },
    RemoveStyle(StyleId),
    /// JSON for the isolated scripts of the module.
    Message(String),
}

/// Space at the edges of the window, in CSS pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Insets {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}
