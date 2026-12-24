use serde::{Deserialize, Serialize};

use crate::{Appearance, Tab, TabId};

/// Identifies a window for as long as the browser runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WindowId(pub u32);

/// A point inside the interface, in CSS pixels. It is outside if the pointer has left the window.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Moves tabs to other windows of the same profile. Their pages do not load again.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TransferCommand {
    /// The user drags a tab outside of the tab bar. An image of this size follows the pointer.
    Drag {
        id: TabId,
        pointer: Point,
        width: f64,
        height: f64,
    },
    /// The user lets go of it there. If it stays where it was, the answer is a
    /// [`UiEvent::TabMoved`](crate::UiEvent::TabMoved).
    Drop,
    /// The tab is back in its bar, or the user gave up.
    Cancel,
    /// Puts the tab that was dropped on this window in front of another one, or at the end.
    Take { before: Option<TabId> },
    /// The image that follows the pointer wants to know what it shows. The answer is a
    /// [`UiEvent::DragImage`](crate::UiEvent::DragImage).
    DescribeImage,
    /// Moves a tab to another window, or to a new one.
    Move { id: TabId, window: Option<WindowId> },
    /// Brings the tabs of another window here, or those of all others. Windows without tabs close.
    Merge { window: Option<WindowId> },
}

/// A tab from another window that is over the interface of this one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct IncomingTab {
    pub pointer: Point,
    pub pinned: bool,
    /// Whether the user let go of it. The interface answers with [`TransferCommand::Take`].
    pub dropped: bool,
}

/// What follows the pointer while the user drags a tab outside of the tab bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DragImage {
    pub appearance: Appearance,
    pub tab: Tab,
}

/// A window to which a tab can move. `Debug` hides what it shows.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OtherWindow {
    pub id: WindowId,
    /// The visible tab.
    pub tab: Tab,
    /// How many tabs it has besides that.
    pub others: u32,
}

impl std::fmt::Debug for OtherWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OtherWindow")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}
