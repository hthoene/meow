//! What the user wants to see in a profile.

use meow_ui_protocol::AppId;

/// Nothing in particular means the window that was used last, or a first one.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Opening {
    /// These come in tabs.
    pub(crate) addresses: Addresses,
    /// These come in windows of their own, without another one.
    pub(crate) apps: Vec<AppId>,
}

/// `Debug` hides them to keep them out of logs.
#[derive(Default, Clone, PartialEq, Eq)]
pub(crate) struct Addresses(pub(crate) Vec<String>);

impl std::fmt::Debug for Addresses {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Addresses(..)")
    }
}

impl Opening {
    /// An empty address means nothing in particular.
    pub(crate) fn address(address: String) -> Self {
        let addresses = Some(address).filter(|address| !address.is_empty());
        Self {
            addresses: Addresses(addresses.into_iter().collect()),
            apps: Vec::new(),
        }
    }

    pub(crate) fn append(&mut self, mut other: Self) {
        self.addresses.0.append(&mut other.addresses.0);
        self.apps.append(&mut other.apps);
    }

    /// Whether it needs a window with tabs.
    pub(crate) fn has_tabs(&self) -> bool {
        self.apps.is_empty() || !self.addresses.0.is_empty()
    }
}
