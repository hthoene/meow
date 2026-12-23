//! Menus, and the buttons that open them.

use serde::{Deserialize, Serialize};

/// A position inside the interface, in CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The button that opens a menu or the popup of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Anchor {
    pub button: Rect,
    /// When the mouse went down on the button, in milliseconds since 1970. If that took the focus
    /// from what is open below the button, the click only closes it. `None` always opens it.
    pub pressed_at: Option<f64>,
}

/// A menu that opens as a page of its own, above the website.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Menu {
    /// Everything that has no button of its own.
    Main,
    /// The size of the visible page.
    Zoom,
    Profiles,
    /// The version that waits for the user.
    Update,
    /// The menus of the tab bar, about what [`OpenTabMenu`](crate::UiCommand::OpenTabMenu) says.
    Tabs,
    Downloads,
    /// The downloads with the question whether to cancel them, because the last window closes.
    CloseWithDownloads,
    /// The same before a restart into a new version.
    RestartWithDownloads,
    /// The menus with bookmarks, about what [`OpenMenu`](crate::BookmarkCommand::OpenMenu) says.
    Bookmarks,
    /// Bookmarks below their folder in the bookmarks bar.
    BookmarkFolder,
    /// What the user can do with an entry of the bookmarks bar.
    BookmarkActions,
}
