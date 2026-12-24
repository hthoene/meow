//! Leads from a browser to the modules of its profile.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex, OnceLock, PoisonError},
};

use meow_core::TabId;
use meow_core::{WebHooks, host_of};
use meow_module_api::{
    navigation::{Visit, Warning},
    tabs,
};

/// Every browser has one, because CEF asks on other threads, where the profile is out of reach. That
/// of a window that Chrome opens on its own is empty until the profile is known.
#[derive(Clone, Default)]
pub(crate) struct Hooks {
    modules: Arc<OnceLock<Arc<WebHooks>>>,
    /// Tabs that show the source of a page, see `xml_text`.
    source_tabs: Arc<Mutex<HashSet<u64>>>,
}

impl Hooks {
    pub(crate) fn new(hooks: Arc<WebHooks>) -> Self {
        Self {
            modules: Arc::new(OnceLock::from(hooks)),
            source_tabs: Arc::default(),
        }
    }

    pub(crate) fn get(&self) -> Option<&WebHooks> {
        self.modules.get().map(Arc::as_ref)
    }

    /// The warning that has to appear instead of a page in a tab or frame.
    pub(crate) fn warning(&self, address: &str, is_main: bool) -> Option<Warning> {
        let mut visit = Visit::new(address, host_of(address));
        visit.main_frame = is_main;
        self.get()?.on_navigation(&visit)
    }

    pub(crate) fn set_source_tab(&self, tab: TabId, is_source: bool) {
        let mut tabs = self
            .source_tabs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if is_source {
            tabs.insert(tab.0.into());
        } else {
            tabs.remove(&tab.0.into());
        }
    }

    pub(crate) fn is_source_tab(&self, tab: tabs::TabId) -> bool {
        let tabs = self
            .source_tabs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        tabs.contains(&tab.raw())
    }

    /// Uses the modules of another browser from now on, unless there already are some.
    pub(crate) fn follow(&self, other: &Self) {
        if let Some(hooks) = other.modules.get() {
            self.modules.get_or_init(|| Arc::clone(hooks));
        }
    }
}
