//! Tabs, windows and navigation.

use crate::error::{Error, Result};

id! {
    /// A tab.
    pub struct TabId;
}

id! {
    /// A browser window.
    pub struct WindowId;
}

id! {
    /// One navigation of a tab, from its start to its end.
    pub struct NavigationId;
}

/// Milliseconds since 1970-01-01 UTC.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Timestamp(pub u64);

record! {
    /// State of a tab at one moment.
    pub struct TabInfo {
        /// The tab.
        id: TabId,
        /// The window it is in.
        window: WindowId,
        ;
        /// Position in the window, starting at 0.
        index: u32,
        /// Address of the current page, empty before the first navigation.
        url: String,
        /// Title of the current page.
        title: String,
        /// Address of the page's icon.
        favicon: Option<String>,
        /// The page is loading.
        loading: bool,
        /// The tab is the visible one of its window.
        active: bool,
        /// The tab is pinned.
        pinned: bool,
        /// The page plays sound, even when it is muted.
        audible: bool,
        /// The user or a module muted the tab.
        muted: bool,
        /// The tab sleeps: it keeps its place and address but has no running page.
        asleep: bool,
        /// The tab belongs to a private window.
        private: bool,
        /// The page uses camera, microphone or screen sharing.
        capturing: bool,
        /// The user typed into the page and has not sent it.
        unsaved_input: bool,
        /// The tab this one was opened from.
        opener: Option<TabId>,
        /// When the tab was last visible.
        last_active: Timestamp,
        /// Stays the same when the tab comes back, after a restart as well. 0 if the browser does not know it.
        key: u64,
        /// Name of the entry in the tab bar that holds this tab, see [`Tabs::gather`].
        gathered: Option<String>,
    }
}

record! {
    /// A tab to open.
    pub struct NewTab {
        /// Address to load.
        url: String,
        ;
        /// Window to open it in, the last active one by default.
        window: Option<WindowId>,
        /// Position in the window, chosen by the browser by default.
        index: Option<u32>,
        /// Open it without switching to it.
        background: bool,
        /// Open it pinned.
        pinned: bool,
        /// Open it asleep: the page loads when the user first looks at it.
        asleep: bool,
        /// Title to show while it is asleep.
        title: Option<String>,
        /// The tab it belongs to.
        opener: Option<TabId>,
        /// History and scroll position from [`Tabs::capture_state`].
        state: Option<TabState>,
    }
}

/// Back/forward history, form content and scroll position of a tab, as opaque bytes.
///
/// A newer Meow reads what an older one wrote. If the bytes are unusable, the tab just loads its address.
#[derive(Clone, PartialEq, Eq)]
pub struct TabState(pub Vec<u8>);

redacted_debug!(TabState);

/// Reads and controls tabs. Needs [`Permission::Tabs`](crate::Permission::Tabs).
///
/// Tabs of private windows are only visible to modules the user allowed there.
pub trait Tabs {
    /// All tabs, or those of one window, in their visible order.
    fn list(&self, window: Option<WindowId>) -> Result<Vec<TabInfo>>;

    /// One tab.
    fn get(&self, tab: TabId) -> Result<TabInfo>;

    /// Opens a tab.
    fn create(&self, tab: NewTab) -> Result<TabId>;

    /// Closes a tab.
    fn close(&self, tab: TabId) -> Result<()>;

    /// Shows a tab, without raising its window.
    fn activate(&self, tab: TabId) -> Result<()>;

    /// Moves a tab to a position in the same or another window.
    fn move_to(&self, tab: TabId, window: WindowId, index: u32) -> Result<()>;

    /// Loads an address.
    fn navigate(&self, tab: TabId, url: &str) -> Result<()>;

    /// Loads the page again, optionally without the cache.
    fn reload(&self, tab: TabId, bypass_cache: bool) -> Result<()>;

    /// Stops loading.
    fn stop(&self, tab: TabId) -> Result<()>;

    /// Moves through the tab's history: -1 is one page back, 1 one page forward.
    fn go(&self, tab: TabId, steps: i32) -> Result<()>;

    /// Pins or unpins a tab.
    fn set_pinned(&self, tab: TabId, pinned: bool) -> Result<()>;

    /// Mutes or unmutes a tab.
    fn set_muted(&self, tab: TabId, muted: bool) -> Result<()>;

    /// Sets the zoom, where 1.0 is the original size.
    fn set_zoom(&self, tab: TabId, factor: f64) -> Result<()>;

    /// Ends the tab's page to free memory. It loads again when the user returns or [`Tabs::wake`] is
    /// called, with its history and scroll position.
    ///
    /// The browser keeps a tab awake that is visible or in use: while it loads, with sound, camera, microphone
    /// or screen sharing, a running download or input. A tab that stays awake is not reported.
    fn sleep(&self, tab: TabId) -> Result<()>;

    /// Loads the page of a sleeping tab.
    fn wake(&self, tab: TabId) -> Result<()>;

    /// Memory the tab's page uses, in bytes. Shared processes are divided between their tabs.
    fn memory(&self, tab: TabId) -> Result<u64>;

    /// Saves history, form content and scroll position for [`NewTab::state`].
    fn capture_state(&self, tab: TabId) -> Result<TabState>;

    /// Moves tabs out of the bar into one entry with this name, per window, or back if the name is empty.
    ///
    /// The browser leaves out tabs that are visible or pinned, waits while the user is about to use the bar,
    /// and puts a tab back once it is shown or alone in its entry.
    fn gather(&self, tabs: &[TabId], name: &str) -> Result<()> {
        let _ = (tabs, name);
        Err(Error::unsupported("gathering tabs"))
    }

    /// Closes tabs that nobody needs any more, together and without a question of their pages.
    ///
    /// The browser keeps those that are visible, pinned or in use: with sound, camera, microphone or screen
    /// sharing, a running download or input. Afterwards, a notice offers for some minutes to take it back.
    /// Zero shows none. Tabs that stay are not reported.
    fn close_unused(&self, tabs: &[TabId], notice_minutes: u32) -> Result<()> {
        let _ = (tabs, notice_minutes);
        Err(Error::unsupported("closing unused tabs"))
    }
}

names! {
    /// How a window fills the screen.
    #[derive(Default)]
    pub enum WindowState {
        /// Freely placed.
        #[default]
        Normal = "normal",
        /// Hidden in the task bar.
        Minimized = "minimized",
        /// Fills the work area.
        Maximized = "maximized",
        /// Covers the whole screen.
        Fullscreen = "fullscreen",
    }
}

/// Position and size of a window in device-independent pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// Distance from the left edge of the primary screen.
    pub x: i32,
    /// Distance from the top edge of the primary screen.
    pub y: i32,
    /// Width.
    pub width: u32,
    /// Height.
    pub height: u32,
}

record! {
    /// State of a browser window at one moment.
    pub struct WindowInfo {
        /// The window.
        id: WindowId,
        /// Place on screen when it is neither maximized nor in fullscreen.
        bounds: Bounds,
        ;
        /// How it fills the screen.
        state: WindowState,
        /// It has the keyboard focus.
        focused: bool,
        /// It is a private window.
        private: bool,
        /// Its visible tab.
        active_tab: Option<TabId>,
    }
}

record! {
    /// A window to open.
    #[derive(Default)]
    pub struct NewWindow {
        ;
        /// Its tabs. Empty opens the start page.
        tabs: Vec<NewTab>,
        /// Place on screen, chosen by the browser by default.
        bounds: Option<Bounds>,
        /// How it fills the screen.
        state: WindowState,
        /// Open a private window.
        private: bool,
    }
}

/// Reads and controls windows. Needs [`Permission::Tabs`](crate::Permission::Tabs).
pub trait Windows {
    /// All windows, the most recently used one first.
    fn list(&self) -> Result<Vec<WindowInfo>>;

    /// One window.
    fn get(&self, window: WindowId) -> Result<WindowInfo>;

    /// Opens a window.
    fn create(&self, window: NewWindow) -> Result<WindowId>;

    /// Closes a window with its tabs.
    fn close(&self, window: WindowId) -> Result<()>;

    /// Raises a window and gives it the keyboard focus.
    fn focus(&self, window: WindowId) -> Result<()>;

    /// Changes how a window fills the screen.
    fn set_state(&self, window: WindowId, state: WindowState) -> Result<()>;

    /// Moves and resizes a window.
    fn set_bounds(&self, window: WindowId, bounds: Bounds) -> Result<()>;
}

names! {
    /// Why a tab navigated.
    #[derive(Default)]
    pub enum Transition {
        /// The user followed a link.
        Link = "link",
        /// The user typed an address or picked a suggestion.
        Typed = "typed",
        /// The user sent a form.
        Form = "form",
        /// The user reloaded the page.
        Reload = "reload",
        /// The user moved through the tab's history.
        History = "history",
        /// The page changed its address without loading.
        SameDocument = "same-document",
        /// Meow restored the tab.
        Restore = "restore",
        /// A module or the page itself caused it, or the reason is unknown.
        #[default]
        Other = "other",
    }
}

record! {
    /// Progress of a navigation in a tab's main frame.
    pub struct Navigation {
        /// The navigation. All its events carry the same number.
        id: NavigationId,
        /// The tab.
        tab: TabId,
        /// The address, after redirects as far as they are known.
        url: String,
        ;
        /// Why the tab navigated.
        transition: Transition,
        /// The tab belongs to a private window.
        private: bool,
        /// HTTP status, once known.
        status: Option<u16>,
        /// Title of the page, once known.
        title: String,
        /// Why it failed, as Chromium's error name such as `ERR_NAME_NOT_RESOLVED`.
        error: Option<String>,
    }
}
