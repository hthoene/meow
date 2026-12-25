use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{
    Appearance, BlockedPopup, Connection, OtherWindow, PageAddress, PageQuestion, TabAccount,
    TabMedia, WebsiteName, Zoom,
};

/// Identifies a tab for as long as the browser runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TabId(pub u32);

/// One tab. `Debug` hides what the user visits to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are independent of each other"
)]
pub struct Tab {
    pub id: TabId,
    /// Empty until the page has a title.
    pub title: String,
    /// The full address. Empty for a new tab.
    pub url: String,
    /// Whose page is at the address, or none if it belongs to no website.
    pub website: Option<WebsiteName>,
    /// None as long as the website has a single account.
    pub account: Option<TabAccount>,
    /// None as long as nobody knows, for example while the page loads.
    pub connection: Option<Connection>,
    /// The site icon as a `data:` or `meow:` address, so showing it never uses the network.
    pub icon: Option<String>,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// Stands in front of the others and only shows its icon.
    pub pinned: bool,
    /// Has no page at the moment. It loads as soon as the tab is shown.
    pub asleep: bool,
    /// The group it belongs to. The tabs of a group stand next to each other.
    pub group: Option<GroupName>,
    /// When it was last visible, in milliseconds since 1970.
    #[cfg_attr(test, ts(type = "number"))]
    pub last_used: u64,
    /// What the page wants to know from the user first.
    pub question: Option<PageQuestion>,
    /// The windows that the page could not open.
    pub blocked_popups: Vec<BlockedPopup>,
    /// Whether the user can install the website, see [`AppCommand::Install`](crate::AppCommand::Install).
    pub installable: bool,
    pub zoom: Zoom,
    pub media: TabMedia,
    /// The page has not responded for a while.
    pub unresponsive: bool,
}

/// Name of a group of tabs, which is their website. `Debug` hides it to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct GroupName(pub String);

impl fmt::Debug for GroupName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("GroupName(..)")
    }
}

impl fmt::Debug for Tab {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tab")
            .field("id", &self.id)
            .field("loading", &self.loading)
            .finish_non_exhaustive()
    }
}

/// Where a tab stands, see [`UiEvent::TabsArranged`](crate::UiEvent::TabsArranged).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TabPlace {
    pub id: TabId,
    pub group: Option<GroupName>,
}

/// How tabs behave.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is a switch of its own"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct TabSettings {
    pub start: StartTabs,
    /// Whether pinned tabs of the last time load by themselves. All others wait until they are shown.
    pub load_pinned: bool,
    /// Whether several tabs of a website form a group.
    pub group_websites: bool,
    /// Whether an address that is already open leads to its tab instead of a second one.
    pub avoid_duplicates: bool,
    /// Whether that also reloads the tab if this computer serves the page.
    pub reload_local: bool,
    /// Whether closed tabs can still be reopened after a restart.
    pub keep_closed: bool,
    /// How long, in days.
    pub closed_days: u32,
}

impl Default for TabSettings {
    fn default() -> Self {
        Self {
            start: StartTabs::default(),
            load_pinned: true,
            group_websites: true,
            avoid_duplicates: true,
            reload_local: true,
            keep_closed: true,
            closed_days: 3,
        }
    }
}

/// The tabs that a profile starts with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum StartTabs {
    /// Those that were open last.
    #[default]
    Continue,
    NewTab,
}

/// Identifies a closed tab for as long as the profile is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ClosedTabId(pub u32);

/// A tab that can be reopened. `Debug` hides what the user visited.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ClosedTab {
    pub id: ClosedTabId,
    /// Can be empty.
    pub title: String,
    pub url: PageAddress,
}

impl fmt::Debug for ClosedTab {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClosedTab")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// What a menu of the tab bar is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TabMenuTopic {
    Tab {
        id: TabId,
    },
    /// The windows to which this tab can move.
    Windows {
        id: TabId,
    },
    /// The free space beside the tabs.
    Bar,
    /// The windows whose tabs can come here.
    Merge,
    RecentlyClosed,
}

/// Where a tab can move, apart from the bar it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum TabTransfer {
    Impossible,
    /// It is already the only one of the only window.
    Nowhere,
    NewWindow,
    /// To a window that is already open, or a new one.
    Windows,
}

/// Everything a menu of the tab bar shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TabMenu {
    pub appearance: Appearance,
    pub content: TabMenuContent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum TabMenuContent {
    Tab {
        id: TabId,
        pinned: bool,
        /// Whether there are tabs that [`UiCommand::CloseOtherTabs`](crate::UiCommand::CloseOtherTabs)
        /// closes.
        has_others: bool,
        /// The same for [`UiCommand::CloseTabsAfter`](crate::UiCommand::CloseTabsAfter).
        has_next: bool,
        transfer: TabTransfer,
        can_reopen: bool,
    },
    Windows {
        id: TabId,
        /// Whether the tab can get a window of its own, because it is not the only one.
        can_leave: bool,
        windows: Vec<OtherWindow>,
    },
    Bar {
        can_reopen: bool,
        /// How many windows have tabs that can come here.
        other_windows: u32,
    },
    Merge {
        windows: Vec<OtherWindow>,
    },
    /// The one that was closed last comes first.
    RecentlyClosed {
        tabs: Vec<ClosedTab>,
    },
}
