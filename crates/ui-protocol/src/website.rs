use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{PageAddress, Permission};

/// The host of a website, divided so that nobody can hide behind a long name. `Debug` hides it to keep it
/// out of logs.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WebsiteName {
    /// What its owner can choose freely, such as `www.`, or nothing.
    pub before: String,
    /// The registered domain with the port, which tells whose website it is.
    pub domain: String,
}

impl fmt::Debug for WebsiteName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WebsiteName(..)")
    }
}

/// How the page of a tab arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Connection {
    /// Nobody else can read or change it.
    Secure,
    Insecure,
}

/// Who vouches for a website. `Debug` hides it like the website itself.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Certificate {
    /// Both can be empty, because certificates do not have to name them.
    pub issued_to: String,
    pub issued_by: String,
    /// In milliseconds since 1970.
    pub valid_until: f64,
}

impl fmt::Debug for Certificate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Certificate(..)")
    }
}

/// What happens if a website wants something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Decision {
    /// The user gets a question. Pop-ups never ask.
    Ask,
    Allowed,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct SitePermission {
    pub permission: Permission,
    pub decision: Decision,
}

/// What the card of the visible website shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WebsiteDetails {
    pub website: WebsiteName,
    /// None if nothing arrived, for example without a network.
    pub connection: Option<Connection>,
    pub certificate: Option<Certificate>,
    /// The usual ones and all others that are decided.
    pub permissions: Vec<SitePermission>,
}

/// What the user decided for a website.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct DecidedWebsite {
    pub website: WebsiteName,
    pub permissions: Vec<SitePermission>,
}

/// Identifies a blocked window for as long as the browser runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PopupId(pub u32);

/// A window that a page wanted to open on its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct BlockedPopup {
    pub id: PopupId,
    pub address: PageAddress,
}

/// What the user does about a website.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WebsiteCommand {
    /// Asks for the visible website. The answer is [`UiEvent::Website`](crate::UiEvent::Website).
    Describe,
    /// Has no effect if another website is visible by now.
    Decide {
        website: WebsiteName,
        permission: Permission,
        decision: Decision,
    },
    /// Opens a window from [`Tab::blocked_popups`](crate::Tab::blocked_popups) of the visible tab.
    OpenPopup { id: PopupId },
    /// Asks for all websites with decisions. The answer is
    /// [`UiEvent::DecidedWebsites`](crate::UiEvent::DecidedWebsites), and it comes again after every change.
    List,
    /// Forgets all decisions for a website.
    Reset { website: WebsiteName },
}
