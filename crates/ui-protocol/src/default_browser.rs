use serde::{Deserialize, Serialize};

/// Where links from other programs open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum DefaultBrowser {
    Meow,
    Another,
    /// The system cannot offer this Meow, because it is not installed.
    NotInstalled,
    /// The user wanted Meow, but the system did not let them choose.
    Failed,
}
