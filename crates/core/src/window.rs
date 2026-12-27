//! One window of a profile.

use meow_module_api::{tabs::Timestamp, ui::SurfaceId};
use meow_ui_protocol::{
    AppId, BookmarkMenuTopic, ModuleButton, QuestionId, ShownMenu, TabMenuTopic, WindowState,
};

use crate::{TabId, WindowId, WindowPlace, profile::Suggesting, session::SavedWindow, tabs::Tabs};

/// What a menu is about.
#[derive(Debug, Clone)]
pub(crate) enum MenuTopic {
    Main,
    Steps(StepDirection),
    Zoom,
    Tabs(TabMenuTopic),
    Bookmarks(BookmarkMenuTopic),
    Question(QuestionCard),
    Website,
    Accounts,
    Popups,
    InstallApp,
    TabList,
}

/// Where the pages are that a menu lists, seen from the visible one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepDirection {
    Back,
    Forward,
}

/// The card with the question of a page.
#[derive(Debug, Clone, Copy)]
pub(crate) struct QuestionCard {
    pub(crate) id: QuestionId,
    /// None until the user can see it.
    pub(crate) shown_at: Option<Timestamp>,
}

pub(crate) struct Window {
    pub(crate) id: WindowId,
    /// The installed website that has the window for itself, with a single tab and without a tab bar.
    pub(crate) app: Option<AppId>,
    pub(crate) tabs: Tabs,
    pub(crate) state: WindowState,
    /// None until the window is visible, unless it returned.
    pub(crate) place: Option<WindowPlace>,
    pub(crate) shown: bool,
    /// The window that has to stay in front of this one when it appears.
    pub(crate) behind: Option<WindowId>,
    /// Tabs that load once the window is shown, and whether each one becomes active. On Windows, the
    /// interface stays blank if a second page exists before that.
    pub(crate) waiting: Vec<(TabId, bool)>,
    /// Its tabs when the user decided to close the window. They disappear one after the other then.
    pub(crate) closing: Option<SavedWindow>,
    /// What the last menu was about, which may still be open.
    pub(crate) menu: Option<MenuTopic>,
    /// The menu that the user sees, if its button stands out.
    pub(crate) shown_menu: Option<ShownMenu>,
    /// Whether the interface shows the visible page as a bookmark.
    pub(crate) is_page_saved: bool,
    /// The buttons of modules that the interface shows.
    pub(crate) buttons: Vec<ModuleButton>,
    /// The panel that a module opens, until the interface tells where its button is.
    pub(crate) requested_panel: Option<SurfaceId>,
    /// What the address bar suggests while the user types.
    pub(crate) suggesting: Option<Suggesting>,
}

impl Window {
    pub(crate) fn new(id: WindowId) -> Self {
        Self {
            id,
            app: None,
            tabs: Tabs::default(),
            state: WindowState {
                maximized: false,
                focused: true,
                hidden_edge: 0,
            },
            place: None,
            shown: false,
            behind: None,
            waiting: Vec::new(),
            buttons: Vec::new(),
            requested_panel: None,
            suggesting: None,
            closing: None,
            menu: None,
            shown_menu: None,
            is_page_saved: false,
        }
    }

    /// Whether nothing is left that could keep it open. The engine still closes it.
    pub(crate) fn is_ending(&self) -> bool {
        let mut tabs = self.tabs.all().iter();
        self.closing.is_some() && !tabs.any(|tab| tab.is_in_engine)
    }
}
