use serde::{Deserialize, Serialize};

use crate::BookmarkMenuTopic;

/// What the main menu offers besides the settings and the zoom, which have commands of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum MainMenuEntry {
    NewWindow,
    /// A window whose pages leave nothing in the profile.
    PrivateWindow,
    Bookmarks,
    History,
    Downloads,
    Extensions,
    /// The visible page fills the screen.
    FullScreen,
    FindOnPage,
    Print,
    ClearBrowsingData,
}

/// A menu whose button stands out while it is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ShownMenu {
    Main,
    Back,
    Forward,
    Zoom,
    Bookmarks {
        topic: BookmarkMenuTopic,
    },
    /// The card with the question of a page.
    Question,
    Website,
    Accounts,
    Popups,
    InstallApp,
    TabList,
}
