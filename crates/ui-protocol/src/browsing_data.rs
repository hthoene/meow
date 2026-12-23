use serde::{Deserialize, Serialize};

/// How far back something is cleared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum TimeSpan {
    LastHour,
    /// The last 24 hours.
    LastDay,
    LastWeek,
    All,
}

/// What is cleared.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is a checkbox of its own"
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BrowsingData {
    /// The visited pages and the closed tabs.
    pub history: bool,
    /// Cookies and everything else that websites store.
    pub cookies: bool,
    /// Files that would otherwise load again.
    pub cache: bool,
    /// The list of downloads, but not the files.
    pub downloads: bool,
}

/// What the interface asks the core to do with the data of websites.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum BrowsingDataCommand {
    /// Asks how many pages were visited. The answer is a
    /// [`UiEvent::VisitedPagesCounted`](crate::UiEvent::VisitedPagesCounted).
    CountPages { span: TimeSpan },
    /// Asks for the size of the cached files. The answer is a
    /// [`UiEvent::CacheMeasured`](crate::UiEvent::CacheMeasured).
    MeasureCache,
    /// Clears this data for good. The answer is a
    /// [`UiEvent::BrowsingDataCleared`](crate::UiEvent::BrowsingDataCleared).
    Clear { span: TimeSpan, data: BrowsingData },
}
