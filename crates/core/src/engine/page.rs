//! What happens to the page of a tab.

use meow_module_api::tabs::Transition;
use meow_ui_protocol::{Connection, PageProblem, TabId, Zoom};

use super::WindowId;

/// Progress of a navigation in the main frame of a tab.
#[derive(PartialEq, Eq)]
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub enum NavigationStep {
    Started {
        address: String,
        /// It continues the running navigation with another address.
        is_redirect: bool,
    },
    /// The new page replaces the old one.
    Committed {
        address: String,
        transition: Transition,
    },
    Finished {
        /// None if the page did not come from a server.
        status: Option<u16>,
    },
    Failed {
        address: String,
        /// Chromium's name, such as `ERR_NAME_NOT_RESOLVED`.
        error: String,
    },
}

/// Why a tab shows no page.
#[derive(Clone, PartialEq)]
#[expect(missing_debug_implementations, reason = "titles must not be printed")]
pub struct PageFailure {
    pub problem: PageProblem,
    /// What Chromium or the system calls it. Can be empty.
    pub code: String,
    /// The one of the page if it was already there, otherwise empty.
    pub title: String,
}

/// What changed about the page of a tab.
#[derive(PartialEq, Eq)]
#[expect(
    missing_debug_implementations,
    reason = "addresses and titles must not be printed"
)]
pub enum TabChange {
    Title(String),
    Address(String),
    /// The site icon as a `data:` address, or none if the page has no usable one.
    Icon(Option<String>),
    Loading {
        loading: bool,
        can_go_back: bool,
        can_go_forward: bool,
    },
    /// How the page arrived, or none if there is none from a website.
    Connection(Option<Connection>),
    /// The size may have changed, by any means.
    Zoom(Zoom),
    /// Whether the page plays sound, even if nobody hears it.
    Audible(bool),
    Muted(bool),
    /// Whether the page uses these devices.
    Recording {
        camera: bool,
        microphone: bool,
    },
    /// Whether the page reacts. The engine only watches the one that the user looks at.
    Responding(bool),
}

/// A tab the engine created on its own, because the page of another one opened it.
#[derive(Clone, PartialEq, Eq)]
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct NewTab {
    pub id: TabId,
    /// The one from [`EventHandler::window_for_tabs`](super::EventHandler::window_for_tabs).
    pub window: WindowId,
    pub foreground: bool,
    /// Where it leads if the user followed a link and the new page has no connection to the old one.
    pub link: Option<String>,
}
