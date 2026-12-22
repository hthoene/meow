use serde::{Deserialize, Serialize};

use crate::{Appearance, BrowserState, ExtensionAction, Tab, TabId, WindowState};

/// What the core reports to the interface.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum UiEvent {
    /// The whole state, sent in answer to [`UiCommand::Ready`](crate::UiCommand::Ready).
    Snapshot {
        state: BrowserState,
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
    TabActivated {
        id: TabId,
    },
    WindowChanged {
        window: WindowState,
    },
    ExtensionsChanged {
        extensions: Vec<ExtensionAction>,
    },
    AppearanceChanged {
        appearance: Appearance,
    },
    /// Moves the keyboard focus into the address bar and selects its text.
    FocusAddressBar,
}
