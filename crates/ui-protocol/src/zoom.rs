use serde::{Deserialize, Serialize};

/// How large the page of a tab is shown. All pages of a website share it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Zoom {
    pub percent: u32,
    /// Whether it is another size than pages usually have.
    pub changed: bool,
    pub can_enlarge: bool,
    pub can_shrink: bool,
}

impl Default for Zoom {
    fn default() -> Self {
        Self {
            percent: 100,
            changed: false,
            can_enlarge: true,
            can_shrink: true,
        }
    }
}

/// What the user does with the [`Zoom`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ZoomStep {
    Enlarge,
    Shrink,
    /// Returns to the usual size.
    Reset,
}
