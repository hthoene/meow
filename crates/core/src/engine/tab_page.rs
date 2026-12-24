use std::fmt;

/// The pages that a tab can return to, together with the visible one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TabPages {
    /// In the order in which the tab showed them.
    pub all: Vec<TabPage>,
    /// The position of the visible one.
    pub current: u32,
}

/// `Debug` hides which page it is.
#[derive(Clone, PartialEq, Eq)]
pub struct TabPage {
    pub address: String,
    /// Can be empty.
    pub title: String,
}

impl fmt::Debug for TabPage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("TabPage(..)")
    }
}
