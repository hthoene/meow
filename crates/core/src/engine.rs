//! What the core needs from a browser engine.

use std::fmt;

use crate::{Extension, ExtensionId, KeyPress, Privacy, Rect, TabId, WindowState};

/// Shows web pages and the interface. All methods are called on the UI thread and return at once.
/// Results arrive as an [`EngineEvent`], never from inside the call.
pub trait Engine {
    /// Creates a hidden tab. It stays hidden until [`Engine::show_tab`].
    fn open_tab(&self, address: &str) -> TabId;
    /// Asks the page to close. The tab is gone once [`EngineEvent::TabClosed`] arrives, which never
    /// happens if the user decides to stay on the page.
    fn close_tab(&self, tab: TabId);
    /// Shows this tab instead of the current one and gives it the keyboard focus.
    fn show_tab(&self, tab: TabId);

    fn navigate(&self, tab: TabId, address: &str);
    fn go_back(&self, tab: TabId);
    fn go_forward(&self, tab: TabId);
    fn reload(&self, tab: TabId);
    fn stop(&self, tab: TabId);

    /// Shows the window for the first time.
    fn show_window(&self);
    fn minimize_window(&self);
    fn toggle_maximize_window(&self);
    /// Closes every tab and then the window.
    fn close_window(&self);
    /// Reserves space at the edges of the window for the interface. Pages use the rest.
    fn set_page_insets(&self, insets: Insets);

    /// Whether pages and the windows of the engine use dark colours.
    fn set_dark(&self, dark: bool);
    /// Protects pages that load from now on. Called before the first tab opens.
    fn set_privacy(&self, privacy: &Privacy);
    /// Gives the interface the keyboard focus.
    fn focus_interface(&self);
    /// Sends a message to every page of the interface.
    fn send_to_interface(&self, message: &str);

    /// Opens the popup of an extension below `anchor`, a place in the interface.
    fn open_extension_popup(&self, extension: &ExtensionId, anchor: Rect);
}

/// Space at the edges of the window, in CSS pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Insets {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

/// Receives the events of an [`Engine`] on the UI thread.
pub trait EventHandler {
    fn handle(&mut self, event: EngineEvent);
}

/// Something that happened in the engine.
#[derive(PartialEq)]
pub enum EngineEvent {
    /// A page of the interface sent this message.
    InterfaceMessage(String),
    /// A page opened a tab that already exists in the engine.
    TabOpened(NewTab),
    /// Something without a tab of its own, such as an extension, wants an address in a new tab,
    /// or the new tab page if it names none.
    TabRequested {
        address: String,
        foreground: bool,
    },
    TabClosed(TabId),
    TabChanged {
        tab: TabId,
        change: TabChange,
    },
    WindowChanged(WindowState),
    /// The user wants to close the window by other means than the interface.
    WindowCloseRequested,
    ExtensionsChanged(Vec<Extension>),
    /// A key combination that is a shortcut of the browser.
    Shortcut(KeyPress),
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
}

/// A tab the engine created on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewTab {
    pub id: TabId,
    /// The tab whose page opened it.
    pub opener: TabId,
    pub foreground: bool,
}

/// Leaves out addresses, titles and messages, which must never reach a log.
impl fmt::Debug for EngineEvent {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InterfaceMessage(_) => "InterfaceMessage",
            Self::TabOpened(_) => "TabOpened",
            Self::TabRequested { .. } => "TabRequested",
            Self::TabClosed(_) => "TabClosed",
            Self::TabChanged { .. } => "TabChanged",
            Self::WindowCloseRequested => "WindowCloseRequested",
            Self::WindowChanged(_) => "WindowChanged",
            Self::ExtensionsChanged(_) => "ExtensionsChanged",
            Self::Shortcut(_) => "Shortcut",
        })
    }
}
