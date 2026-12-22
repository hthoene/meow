use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Appearance, PageAddress};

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
    /// The site icon as a `data:` or `meow:` address, so showing it never uses the network.
    pub icon: Option<String>,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// Stands in front of the others and only shows its icon.
    pub pinned: bool,
    /// Has no page at the moment. It loads as soon as the tab is shown.
    pub asleep: bool,
    /// Not in the bar itself, but in the entry with this name.
    pub gathered: Option<EntryName>,
}

/// Name of an entry in the tab bar that holds several tabs, mostly a website. `Debug` hides it to keep it
/// out of logs.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct EntryName(pub String);

impl fmt::Debug for EntryName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EntryName(..)")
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

/// How tabs behave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct TabSettings {
    pub start: StartTabs,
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
    /// The free space beside the tabs.
    Bar,
    RecentlyClosed,
    /// An entry that holds several tabs.
    Gathered {
        name: EntryName,
    },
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
        can_reopen: bool,
    },
    Bar {
        can_reopen: bool,
    },
    /// The one that was closed last comes first.
    RecentlyClosed {
        tabs: Vec<ClosedTab>,
    },
    /// The one that was used last comes first.
    Gathered {
        name: EntryName,
        tabs: Vec<GatheredTab>,
    },
}

/// A tab in the list of an entry. `Debug` hides what the user visits.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct GatheredTab {
    pub id: TabId,
    /// Can be empty.
    pub title: String,
    pub url: PageAddress,
}

impl fmt::Debug for GatheredTab {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GatheredTab")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}
