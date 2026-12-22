//! Leads from a browser to the modules of its profile.

use std::sync::{Arc, OnceLock};

use meow_core::{WebHooks, host_of};
use meow_module_api::navigation::{Visit, Warning};

/// Every browser has one, because CEF asks on other threads, where the profile is out of reach. That
/// of a window that Chrome opens on its own is empty until the profile is known.
#[derive(Clone, Default)]
pub(crate) struct Hooks(Arc<OnceLock<Arc<WebHooks>>>);

impl Hooks {
    pub(crate) fn new(hooks: Arc<WebHooks>) -> Self {
        Self(Arc::new(OnceLock::from(hooks)))
    }

    pub(crate) fn get(&self) -> Option<&WebHooks> {
        self.0.get().map(Arc::as_ref)
    }

    /// The warning that has to appear instead of a page in a tab or frame.
    pub(crate) fn warning(&self, address: &str, is_main: bool) -> Option<Warning> {
        let mut visit = Visit::new(address, host_of(address));
        visit.main_frame = is_main;
        self.get()?.on_navigation(&visit)
    }

    /// Uses the modules of another browser from now on, unless there already are some.
    pub(crate) fn follow(&self, other: &Self) {
        if let Some(hooks) = other.0.get() {
            self.0.get_or_init(|| Arc::clone(hooks));
        }
    }
}
