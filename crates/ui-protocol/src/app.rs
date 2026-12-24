//! Websites that the user installed as programs of their own.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::WebsiteName;

/// Identifies an installed website for good, also for the system.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AppId(pub String);

/// An installed website. `Debug` hides which one it is to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct InstalledApp {
    pub id: AppId,
    /// What the website calls itself. Only `website` tells whose it is.
    pub name: String,
    pub website: WebsiteName,
    /// As a `data:` address, or none if the website has no usable one.
    pub icon: Option<String>,
}

/// What the visible page offers to install. `Debug` hides it like [`InstalledApp`].
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AppOffer {
    pub name: String,
    pub website: WebsiteName,
    /// None until it is loaded, and if there is none.
    pub icon: Option<String>,
}

impl fmt::Debug for InstalledApp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InstalledApp")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for AppOffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AppOffer(..)")
    }
}

/// What the user does with installed websites.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AppCommand {
    /// The card asks what the visible page offers. The answer is
    /// [`UiEvent::AppOffered`](crate::UiEvent::AppOffered), again once there is an icon.
    DescribeOffer,
    /// Installs that and opens its window.
    Install,
    /// Closes the question without an answer.
    LeaveOffer,
    /// Asks for all of the profile. The answer is [`UiEvent::Apps`](crate::UiEvent::Apps), which also follows
    /// every change.
    List,
    /// Brings the window to the front, or opens it.
    Open { id: AppId },
    /// Closes the window and removes the entry in the system. The website keeps its data.
    Remove { id: AppId },
    /// Opens the page in the window of an installed website once more, in a tab.
    OpenPageInTab,
}
