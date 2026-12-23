//! One window of a profile.

use meow_module_api::ui::SurfaceId;
use meow_ui_protocol::{BookmarkMenuTopic, ModuleButton, TabMenuTopic, WindowState};

use crate::{TabId, WindowId, session::SavedWindow, tabs::Tabs};

/// What a menu is about that gets its content from the core.
#[derive(Debug, Clone)]
pub(crate) enum MenuTopic {
    Tabs(TabMenuTopic),
    Bookmarks(BookmarkMenuTopic),
}

pub(crate) struct Window {
    pub(crate) id: WindowId,
    pub(crate) tabs: Tabs,
    pub(crate) state: WindowState,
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
    /// What the menu with bookmarks is about while the user sees it.
    pub(crate) shown_bookmarks: Option<BookmarkMenuTopic>,
    /// Whether the interface shows the visible page as a bookmark.
    pub(crate) is_page_saved: bool,
    /// The buttons of modules that the interface shows.
    pub(crate) buttons: Vec<ModuleButton>,
    /// The panel that a module opens, until the interface tells where its button is.
    pub(crate) requested_panel: Option<SurfaceId>,
}

impl Window {
    pub(crate) fn new(id: WindowId) -> Self {
        Self {
            id,
            tabs: Tabs::default(),
            state: WindowState {
                maximized: false,
                focused: true,
            },
            shown: false,
            behind: None,
            waiting: Vec::new(),
            buttons: Vec::new(),
            requested_panel: None,
            closing: None,
            menu: None,
            shown_bookmarks: None,
            is_page_saved: false,
        }
    }
}
