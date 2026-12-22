//! One window of a profile.

use meow_ui_protocol::WindowState;

use crate::{WindowId, tabs::Tabs};

pub(crate) struct Window {
    pub(crate) id: WindowId,
    pub(crate) tabs: Tabs,
    pub(crate) state: WindowState,
    pub(crate) shown: bool,
    /// Addresses for more tabs until the window is shown, and whether each one becomes active. On
    /// Windows, the interface stays blank if a second tab exists before that.
    pub(crate) waiting: Vec<(String, bool)>,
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
            closing: false,
        }
    }
}
