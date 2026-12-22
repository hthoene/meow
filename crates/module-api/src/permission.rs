//! What a module may do, and the live record of what the user allowed.

use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

names! {
    /// A right the user grants to a module.
    ///
    /// Own settings, own storage, timers, commands and own surfaces need no permission.
    pub enum Permission {
        /// See open tabs and windows with their addresses, follow navigation, and control them.
        Tabs = "tabs",
        /// Block, redirect and change the requests of web pages.
        Network = "network",
        /// Read and change web pages through scripts and styles.
        Pages = "pages",
        /// Send own requests to the internet.
        Fetch = "fetch",
        /// See, start and control downloads.
        Downloads = "downloads",
        /// Show notifications outside the module's own surfaces.
        Notifications = "notifications",
        /// Read the clipboard.
        ClipboardRead = "clipboard-read",
        /// Replace the clipboard's content.
        ClipboardWrite = "clipboard-write",
        /// Add, change and activate themes.
        Themes = "themes",
        /// Learn when the user clears browsing data, and what.
        BrowsingData = "browsing-data",
    }
}

impl Permission {
    const fn bit(self) -> u64 {
        1 << self as u64
    }
}

/// Permissions a module currently holds.
///
/// Clones share the same state: the browser keeps one and revokes through it, and the module notices with
/// its next call.
#[derive(Clone, Default)]
pub struct Grants(Arc<AtomicU64>);

impl Grants {
    /// Starts with these permissions.
    pub fn new(permissions: impl IntoIterator<Item = Permission>) -> Self {
        let grants = Self::default();
        for permission in permissions {
            grants.grant(permission);
        }
        grants
    }

    /// Allows `permission` from now on.
    pub fn grant(&self, permission: Permission) {
        self.0.fetch_or(permission.bit(), Ordering::Relaxed);
    }

    /// Takes `permission` away from now on.
    pub fn revoke(&self, permission: Permission) {
        self.0.fetch_and(!permission.bit(), Ordering::Relaxed);
    }

    /// Whether `permission` is held right now.
    pub fn allows(&self, permission: Permission) -> bool {
        self.0.load(Ordering::Relaxed) & permission.bit() != 0
    }
}

impl fmt::Debug for Grants {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let held = Permission::ALL
            .iter()
            .filter(|permission| self.allows(**permission));
        formatter.debug_set().entries(held).finish()
    }
}
