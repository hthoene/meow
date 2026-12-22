//! One window of a profile.

use meow_module_api::ui::SurfaceId;
use meow_ui_protocol::{ModuleButton, WindowState};

use crate::{WindowId, tabs::Tabs};

pub(crate) struct Window {
    pub(crate) id: WindowId,
    pub(crate) tabs: Tabs,
    pub(crate) state: WindowState,
    pub(crate) shown: bool,
    /// Addresses for more tabs until the window is shown, and whether each one becomes active. On
    /// Windows, the interface stays blank if a second tab exists before that.
    pub(crate) waiting: Vec<(String, bool)>,
    /// The buttons of modules that the interface shows.
    pub(crate) buttons: Vec<ModuleButton>,
    /// The panel that a module opens, until the interface tells where its button is.
    pub(crate) requested_panel: Option<SurfaceId>,
    /// Whether the user wants the window to close, not only its tabs.
    pub(crate) closing: bool,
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
            waiting: Vec::new(),
            buttons: Vec::new(),
            requested_panel: None,
            closing: false,
        }
    }
}
