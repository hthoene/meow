use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Anchor, Appearance, PageAddress};

/// Identifies a bookmark or folder within its profile, also after a restart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BookmarkId(pub u32);

/// What the user calls a bookmark or folder. `Debug` hides it to keep it out of logs.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BookmarkName(pub String);

impl fmt::Debug for BookmarkName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BookmarkName(..)")
    }
}

/// A saved page or a folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Bookmark {
    pub id: BookmarkId,
    /// The folder that contains it. `None` at the top level.
    pub folder: Option<BookmarkId>,
    /// Can be empty.
    pub name: BookmarkName,
    pub content: BookmarkContent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum BookmarkContent {
    Folder,
    Page {
        url: PageAddress,
        /// Position in [`BookmarkList::icons`].
        icon: Option<u32>,
    },
}

/// Bookmarks and folders. Those of the same folder are in their order.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BookmarkList {
    pub entries: Vec<Bookmark>,
    /// The icons of the websites as `data:` addresses. Pages of the same website share one.
    pub icons: Vec<String>,
}

impl fmt::Debug for BookmarkList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BookmarkList")
            .field("entries", &self.entries)
            .finish_non_exhaustive()
    }
}

/// What the bookmarks bar shows: the beginning of the top level, as far as a window could have room.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BookmarkBar {
    pub list: BookmarkList,
    /// The first one behind them.
    pub next: Option<BookmarkId>,
}

/// What a menu with bookmarks is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum BookmarkMenuTopic {
    /// The menu of the button in the toolbar with everything.
    All,
    /// The same after saving the visible page, whose name and folder the user can change.
    VisiblePage,
    /// The same with the form for this entry.
    Edit { id: BookmarkId },
    /// The same with the question whether to remove a folder and its content.
    Remove { id: BookmarkId },
    /// A folder of the bookmarks bar.
    Folder { id: BookmarkId },
    /// What has no room in the bookmarks bar, from this entry of the top level on.
    Rest { first: BookmarkId },
    /// What the user can do with an entry of the bookmarks bar.
    Actions { id: BookmarkId },
}

/// Everything a menu with bookmarks shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct BookmarkMenu {
    pub appearance: Appearance,
    pub topic: BookmarkMenuTopic,
    pub list: BookmarkList,
    /// Whether the visible page has an address to save.
    pub can_save: bool,
    /// The bookmark of the visible page.
    pub saved: Option<BookmarkId>,
}

/// What the interface asks the core to do with bookmarks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BookmarkCommand {
    /// Opens a menu at `anchor`, which can be a point.
    OpenMenu {
        topic: BookmarkMenuTopic,
        anchor: Anchor,
    },
    /// Leaves the open menu for the one of the button in the toolbar, about this topic.
    RequestMenu {
        topic: BookmarkMenuTopic,
    },
    /// Asks for the content of the open menu. The answer is
    /// [`UiEvent::BookmarkMenu`](crate::UiEvent::BookmarkMenu).
    DescribeMenu,
    /// Closes the open menu, after which the focus is where it was before.
    CloseMenu,
    /// Shows a saved page in the visible tab, or in a new one behind it.
    Open {
        id: BookmarkId,
        new_tab: bool,
    },
    /// Saves the visible page. The open menu goes on with the form for it.
    SaveVisiblePage,
    Rename {
        id: BookmarkId,
        name: BookmarkName,
    },
    /// Puts an entry into a folder or the top level, in front of another one there or at the end.
    Move {
        id: BookmarkId,
        folder: Option<BookmarkId>,
        before: Option<BookmarkId>,
    },
    /// Creates a folder in the place of an entry and puts the entry into it.
    MoveToNewFolder {
        id: BookmarkId,
        name: BookmarkName,
    },
    /// Removes an entry, with everything in it if it is a folder.
    Remove {
        id: BookmarkId,
    },
}
