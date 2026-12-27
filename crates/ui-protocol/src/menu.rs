//! Menus of the interface.

use serde::{Deserialize, Serialize};

/// A menu that opens as a page of its own, above the website.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Menu {
    /// Everything that has no button of its own.
    Main,
    /// The pages before the visible one in its tab.
    Back,
    /// Those after it.
    Forward,
    /// The size of the visible page.
    Zoom,
    /// What a page asks, see [`ShowQuestion`](crate::UiCommand::ShowQuestion).
    Question,
    /// The connection and the permissions of the visible website.
    Website,
    /// The accounts of the visible website.
    Accounts,
    /// The windows that the visible page could not open.
    Popups,
    /// The question whether to install the visible website.
    InstallApp,
    Profiles,
    /// The version that waits for the user.
    Update,
    /// The menus of the tab bar, about what [`OpenTabMenu`](crate::UiCommand::OpenTabMenu) says.
    Tabs,
    /// All tabs of the window, for those that the tab bar has no room for.
    TabList,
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
