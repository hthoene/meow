use std::fmt;

use meow_ui_protocol::Permission;
use serde::{Deserialize, Serialize};

/// Identifies a request within its tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PermissionRequestId(pub u64);

/// A page wants to do something that needs the consent of the user, and waits for
/// [`Engine::answer_permission`](crate::Engine::answer_permission).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionRequest {
    pub id: PermissionRequestId,
    pub site: PermissionSite,
    pub permissions: Vec<Permission>,
    /// Whether the engine keeps the answer for the next time.
    pub is_kept: bool,
}

/// For whom the engine keeps an answer. `Debug` hides what the user visits.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionSite {
    /// The origin of the website that gets the permission.
    pub origin: String,
    /// The address of the page in the tab, which can belong to another website.
    pub page: String,
}

impl fmt::Debug for PermissionSite {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PermissionSite")
    }
}
