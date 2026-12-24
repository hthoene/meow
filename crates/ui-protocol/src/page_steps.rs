use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Appearance, PageAddress, TabId};

/// The pages that a tab showed before or after the visible one, the nearest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PageSteps {
    pub appearance: Appearance,
    pub tab: TabId,
    pub pages: Vec<PageStep>,
}

/// One of these pages. `Debug` hides which one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PageStep {
    /// Its place among all pages of the tab.
    pub position: u32,
    /// Empty for an empty tab.
    pub url: PageAddress,
    pub title: String,
    pub icon: Option<String>,
}

impl fmt::Debug for PageStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PageStep(..)")
    }
}
