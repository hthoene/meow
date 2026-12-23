use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{ClosedTabId, PageAddress};

/// What someone looks for in the history. `Debug` hides it to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SearchText(pub String);

impl fmt::Debug for SearchText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SearchText(..)")
    }
}

/// What the interface asks the core to do with the history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum HistoryCommand {
    /// Opens the page with the history, or shows it where it is open.
    OpenPage,
    /// Asks for the last visits. The answer is a [`UiEvent::HistoryFound`](crate::UiEvent::HistoryFound).
    Find(HistorySearch),
    /// Opens a page in the visible tab, or in a new one behind it.
    Visit { url: PageAddress, new_tab: bool },
    /// Forgets all visits of a page in this time, in milliseconds since 1970 and without the end. Its
    /// closed tabs of that time go with them.
    Remove {
        url: PageAddress,
        #[cfg_attr(test, ts(type = "number"))]
        since: u64,
        #[cfg_attr(test, ts(type = "number"))]
        until: u64,
    },
    /// Takes a tab out of the closed ones.
    ForgetClosedTab { id: ClosedTabId },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct HistorySearch {
    /// Comes back with the answer, because the user may have typed something else by then.
    pub number: u32,
    /// Every word of it is in the title or address of what is found. Empty for all pages.
    pub text: SearchText,
    /// Only visits before this time, in milliseconds since 1970.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub before: Option<u64>,
    /// About how many visits are wanted.
    pub limit: u32,
}

/// The visits that a [`HistorySearch`] found, the last one first.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct HistoryList {
    pub number: u32,
    pub visits: Vec<PageVisit>,
    /// Closed tabs, the last one first. Only for the beginning of the whole history.
    pub closed: Vec<ClosedPage>,
    /// The icons of the websites as `data:` addresses.
    pub icons: Vec<String>,
    /// Where the next search goes on, or none if there is nothing more.
    #[cfg_attr(test, ts(type = "number | null"))]
    pub next: Option<u64>,
}

impl fmt::Debug for HistoryList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HistoryList")
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}

/// One visit of a page. `Debug` hides which one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PageVisit {
    pub url: PageAddress,
    /// Can be empty.
    pub title: String,
    /// Position in [`HistoryList::icons`].
    pub icon: Option<u32>,
    /// In milliseconds since 1970.
    #[cfg_attr(test, ts(type = "number"))]
    pub at: u64,
}

impl fmt::Debug for PageVisit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PageVisit(..)")
    }
}

/// A tab that can be reopened, with the time when it closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ClosedPage {
    pub id: ClosedTabId,
    pub page: PageVisit,
}
