//! Names of features that depend on the platform or on how a module is loaded.
//!
//! A module that cannot work without one lists it in [`Manifest::requires`](crate::Manifest::requires).
//! Otherwise it asks [`HostInfo::has_feature`](crate::host::HostInfo::has_feature) and does without. An
//! unknown name is simply missing, so names can be added at any time.

/// The browser applies [`Rule`](crate::network::Rule)s.
pub const NETWORK_RULES: &str = "network.rules";

/// The module can set a [`RequestFilter`](crate::network::RequestFilter).
pub const REQUEST_FILTER: &str = "network.filter";

/// The module can set a [`NavigationGuard`](crate::navigation::NavigationGuard).
pub const NAVIGATION_GUARD: &str = "network.navigation-guard";

/// The module can set a [`DocumentHook`](crate::pages::DocumentHook).
pub const DOCUMENT_HOOK: &str = "pages.document-hook";

/// The module can set a [`DocumentViewer`](crate::pages::DocumentViewer).
pub const DOCUMENT_VIEWER: &str = "pages.document-viewer";

/// Notifications can appear outside Meow.
pub const SYSTEM_NOTIFICATIONS: &str = "notifications.system";

/// The module has a folder for own files.
pub const STORAGE_DIRECTORY: &str = "storage.directory";
