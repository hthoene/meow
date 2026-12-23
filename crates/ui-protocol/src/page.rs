use serde::{Deserialize, Serialize};

/// What the page of a tab plays and records.
#[expect(
    clippy::struct_excessive_bools,
    reason = "they are independent of each other"
)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct TabMedia {
    /// It plays sound, which nobody hears if it is muted.
    pub audible: bool,
    /// The user or an extension muted the tab.
    pub muted: bool,
    pub camera: bool,
    pub microphone: bool,
}

/// What the user can do about the page of a tab without opening another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PageAction {
    Mute {
        muted: bool,
    },
    /// Gives a page that does not respond more time.
    Wait,
    /// Ends the page with the process that shows it. The tab stays.
    End,
}
