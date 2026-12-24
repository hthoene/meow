//! Keyboard shortcuts, which the user can change.
//!
//! A combination is a text such as `Mod+Shift+T`, in the notation of the interface for modules. `Mod` is Ctrl,
//! and Command on macOS.

use serde::{Deserialize, Serialize};

/// What a shortcut of the browser itself does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum BrowserAction {
    NewTab,
    CloseTab,
    ReopenTab,
    NextTab,
    PreviousTab,
    MoveTabForward,
    MoveTabBack,
    NewWindow,
    PrivateWindow,
    CloseWindow,
    AddressBar,
    Back,
    Forward,
    Reload,
    /// Also loads what the cache has.
    ReloadCompletely,
    FindOnPage,
    FindNext,
    FindPrevious,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    FullScreen,
    Print,
    SavePage,
    OpenFile,
    PageSource,
    DeveloperTools,
    Console,
    InspectElement,
    History,
    Downloads,
    SaveBookmark,
    BookmarkBar,
    ProfileMenu,
    ClearBrowsingData,
    TaskManager,
    FirstTab,
    SecondTab,
    ThirdTab,
    FourthTab,
    FifthTab,
    SixthTab,
    SeventhTab,
    EighthTab,
    LastTab,
}

/// Who gets the keys of a shortcut.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ShortcutOwner {
    Browser { action: BrowserAction },
    Module { module: String, command: String },
}

/// Why a combination cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ShortcutProblem {
    /// It would type something.
    NeedsModifier,
    /// The system or a text field needs it.
    Reserved,
    Taken {
        by: ShortcutOwner,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    pub owner: ShortcutOwner,
    /// What the command of a module is called. The interface names what the browser does.
    pub title: Option<String>,
    /// All combinations with this effect. Menus show the first one. None if there is a problem.
    pub keys: Vec<String>,
    /// Whether the user chose it.
    pub changed: bool,
    /// Why it has no combination, or could not get back its own one.
    pub problem: Option<ShortcutProblem>,
}

/// Shortcuts that belong together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ShortcutGroup {
    pub topic: ShortcutTopic,
    pub shortcuts: Vec<Shortcut>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ShortcutTopic {
    /// Tabs and windows.
    Tabs,
    Page,
    /// What Meow itself shows.
    Meow,
    /// The tabs by their position.
    TabPositions,
    Module {
        name: String,
    },
}

/// What the user does in the list of shortcuts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ShortcutCommand {
    /// From now on, every combination comes back as a
    /// [`UiEvent::ShortcutPressed`](crate::UiEvent::ShortcutPressed) instead of having its effect. Without an owner,
    /// that ends.
    Record {
        owner: Option<ShortcutOwner>,
    },
    /// Nothing changes if there is a problem with the combination.
    Assign {
        owner: ShortcutOwner,
        keys: String,
    },
    Reset {
        owner: ShortcutOwner,
    },
    ResetAll,
}
