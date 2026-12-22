use std::fmt;

use serde::{Deserialize, Serialize};

/// Identifies a warning for as long as the browser runs. The address of the page that shows it ends with
/// this number, so that it never names the website.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct WarningId(pub u32);

/// Why a website is dangerous.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum Threat {
    /// Phishing, malware or fraud. It is not known more precisely.
    Harmful,
    Phishing,
    Malware,
}

/// What the user has to know before a dangerous website opens. `Debug` hides which one it is.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Warning {
    pub id: WarningId,
    /// The domain the decision applies to, with its subdomains.
    pub site: String,
    pub threat: Threat,
    /// The list that contains it. Empty for one the user added.
    pub source: String,
    /// How long the decision to continue applies, or none for as long as Meow runs.
    pub continue_minutes: Option<u32>,
}

impl fmt::Debug for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Warning")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// The address of a website. `Debug` hides it to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PageAddress(pub String);

impl fmt::Debug for PageAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PageAddress(..)")
    }
}
