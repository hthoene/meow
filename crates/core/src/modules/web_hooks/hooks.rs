//! What a single module does to web pages.

use std::{collections::BTreeMap, mem::take, sync::Arc};

use meow_module_api::{
    Error, ErrorKind, Result, UrlPattern,
    host::Guarded,
    navigation::NavigationGuard,
    network::RequestFilter,
    pages::{Document, DocumentHook, DocumentViewer, PageScript},
};
use tracing::error;

use crate::modules::{
    allowance::Kept,
    rules::{RuleSet, Rules},
};

/// Every tab gets a copy.
const MAX_SCRIPT_BYTES: usize = 4 << 20;

/// What one module does to web pages.
#[derive(Clone)]
pub(crate) struct Hooks {
    /// The number of the module, which another start of it does not share.
    pub(super) index: usize,
    pub(super) module: Arc<str>,
    pub(super) sites: Arc<[UrlPattern]>,
    pub(super) filter: Option<Arc<Guarded<dyn RequestFilter>>>,
    pub(super) wants_responses: bool,
    pub(super) rules: Rules,
    pub(super) guard: Option<Arc<Guarded<dyn NavigationGuard>>>,
    pub(super) document_hook: Option<Arc<Guarded<dyn DocumentHook>>>,
    pub(super) document_viewer: Option<Arc<Guarded<dyn DocumentViewer>>>,
    pub(super) scripts: BTreeMap<String, Arc<StoredScript>>,
}

/// A script or style for every page with a certain address.
pub(super) struct StoredScript {
    /// Without the script and the style.
    pub(super) rules: PageScript,
    pub(super) script: Arc<str>,
    pub(super) style: Arc<str>,
    _kept: Kept,
}

impl Hooks {
    pub(super) fn new(index: usize, module: Arc<str>, sites: Arc<[UrlPattern]>) -> Self {
        Self {
            index,
            module,
            sites,
            filter: None,
            wants_responses: false,
            rules: Rules::default(),
            guard: None,
            document_hook: None,
            document_viewer: None,
            scripts: BTreeMap::new(),
        }
    }

    pub(crate) fn set_filter(&mut self, filter: Option<Arc<dyn RequestFilter>>) {
        self.filter = filter.map(|filter| Arc::new(Guarded::new(filter)));
        let filter = self.filter.as_ref();
        self.wants_responses = filter.is_some_and(|filter| filter.wants_responses());
    }

    pub(crate) fn set_rules(&mut self, name: &str, rules: RuleSet) {
        self.rules.set(name, rules);
    }

    pub(crate) fn set_guard(&mut self, guard: Option<Arc<dyn NavigationGuard>>) {
        self.guard = guard.map(|guard| Arc::new(Guarded::new(guard)));
    }

    pub(crate) fn set_document_hook(&mut self, hook: Option<Arc<dyn DocumentHook>>) {
        self.document_hook = hook.map(|hook| Arc::new(Guarded::new(hook)));
    }

    pub(crate) fn set_document_viewer(&mut self, viewer: Option<Arc<dyn DocumentViewer>>) {
        self.document_viewer = viewer.map(|viewer| Arc::new(Guarded::new(viewer)));
    }

    /// Those of an add-on are limited, because the engine keeps a copy for every tab.
    pub(crate) fn add_script(
        &mut self,
        mut script: PageScript,
        kept: Kept,
        is_limited: bool,
    ) -> Result<()> {
        let stored = StoredScript {
            script: take(&mut script.script).into(),
            style: take(&mut script.style).into(),
            rules: script,
            _kept: kept,
        };
        let id = &stored.rules.id;
        let others = self.scripts.iter().filter(|(other, _)| *other != id);
        let others: usize = others.map(|(_, other)| other.length()).sum();
        if is_limited && others.saturating_add(stored.length()) > MAX_SCRIPT_BYTES {
            return Err(Error::new(
                ErrorKind::LimitExceeded,
                format!(
                    "the page scripts of an add-on have at most {} MB together",
                    MAX_SCRIPT_BYTES >> 20
                ),
            ));
        }
        self.scripts.insert(id.clone(), Arc::new(stored));
        Ok(())
    }

    /// Returns whether there was such a script.
    pub(crate) fn remove_script(&mut self, id: &str) -> bool {
        self.scripts.remove(id).is_some()
    }

    /// Undoes everything, because the module has ended.
    pub(crate) fn clear(&mut self) {
        self.set_filter(None);
        self.rules = Rules::default();
        self.guard = None;
        self.document_hook = None;
        self.document_viewer = None;
        self.scripts.clear();
    }

    pub(super) fn may_see(&self, address: &str) -> bool {
        matches_any(&self.sites, address)
    }

    /// Calls a hook, and reports the call in which it breaks.
    pub(super) fn watch<H: ?Sized, T>(
        &self,
        hook: &Guarded<H>,
        call: impl FnOnce(&Guarded<H>) -> T,
    ) -> T {
        let had_failed = hook.has_failed();
        let result = call(hook);
        if !had_failed && hook.has_failed() {
            error!(module = %self.module, "a hook for web pages panicked and is switched off");
        }
        result
    }
}

impl StoredScript {
    fn length(&self) -> usize {
        self.script.len() + self.style.len()
    }

    pub(super) fn fits(&self, document: &Document<'_>) -> bool {
        (document.main_frame || self.rules.all_frames)
            && matches_any(&self.rules.matches, document.url)
            && !matches_any(&self.rules.excludes, document.url)
    }
}

pub(crate) fn matches_any(patterns: &[UrlPattern], address: &str) -> bool {
    patterns.iter().any(|pattern| pattern.matches(address))
}
