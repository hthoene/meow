//! One window of a profile.

use meow_module_api::ui::SurfaceId;
use meow_ui_protocol::{ModuleButton, TabMenuTopic, WindowState};

use crate::{TabId, WindowId, session::SavedWindow, tabs::Tabs};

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
    /// What the menu of the tab bar is about, if it is open.
    pub(crate) menu: Option<TabMenuTopic>,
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
        }
    }
}
