//! What modules do to web pages, in the form the threads of the engine use it.

use std::{
    collections::BTreeMap,
    sync::{Arc, PoisonError, RwLock},
};

use meow_module_api::{
    UrlPattern,
    host::Guarded,
    network::{Request, RequestAction, RequestFilter, ResourceKind, Response, ResponseAction},
    pages::{Document, DocumentHook, PageScript, RunAt, ScriptWorld},
};
use tracing::error;

/// The filters, hooks and page scripts of all modules.
///
/// Every request of every page comes through here. A change replaces the whole list, so that readers
/// hold the lock only long enough to take a reference.
#[derive(Default)]
pub struct WebHooks {
    modules: RwLock<Arc<Vec<Hooks>>>,
}

impl std::fmt::Debug for WebHooks {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("WebHooks").finish_non_exhaustive()
    }
}

/// What one module does to web pages.
#[derive(Clone)]
pub(crate) struct Hooks {
    module: Arc<str>,
    sites: Arc<[UrlPattern]>,
    filter: Option<Arc<Guarded<dyn RequestFilter>>>,
    wants_responses: bool,
    document_hook: Option<Arc<Guarded<dyn DocumentHook>>>,
    scripts: BTreeMap<String, Arc<StoredScript>>,
}

/// A script or style for every page with a certain address.
struct StoredScript {
    rules: PageScript,
    script: Arc<str>,
    style: Arc<str>,
}

/// What belongs into a document before it is shown.
#[derive(Default)]
#[expect(missing_debug_implementations, reason = "the content is long")]
pub struct Additions {
    pub styles: Vec<Arc<str>>,
    /// For the page's own environment.
    pub scripts: Vec<(Arc<str>, RunAt)>,
}

/// A script that runs in every page, separated from the page's own ones.
#[derive(Clone)]
#[expect(missing_debug_implementations, reason = "the content is long")]
pub struct IsolatedScript {
    pub module: Arc<str>,
    pub script: Arc<str>,
    pub run_at: RunAt,
    /// The page has to match one of each list.
    pub matches: [Arc<[UrlPattern]>; 2],
    pub excludes: Arc<[UrlPattern]>,
}

impl WebHooks {
    /// Whether requests have to be shown to [`Self::on_request`].
    pub fn filters_requests(&self) -> bool {
        self.modules().iter().any(|hooks| hooks.filter.is_some())
    }

    /// Whether responses have to be shown to [`Self::on_response`].
    pub fn filters_responses(&self) -> bool {
        self.modules().iter().any(|hooks| hooks.wants_responses)
    }

    /// The decision of all modules about a request.
    pub fn on_request(&self, request: &Request<'_>) -> RequestAction {
        let page = page_address(request);
        let mut decision = RequestAction::Allow;
        for hooks in self.modules().iter().filter(|hooks| hooks.may_see(page)) {
            if let Some(filter) = &hooks.filter {
                let action = hooks.watch(filter, |filter| filter.on_request(request));
                decision = stronger(decision, action);
            }
        }
        decision
    }

    /// The decision of all modules about a response.
    pub fn on_response(&self, response: &Response<'_>) -> ResponseAction {
        let page = page_address(response.request);
        let mut changes = Vec::new();
        for hooks in self.modules().iter().filter(|hooks| hooks.may_see(page)) {
            let Some(filter) = hooks.filter.as_ref().filter(|_| hooks.wants_responses) else {
                continue;
            };
            match hooks.watch(filter, |filter| filter.on_response(response)) {
                ResponseAction::Block => return ResponseAction::Block,
                ResponseAction::ModifyHeaders(more) => changes.extend(more),
                _ => {}
            }
        }
        if changes.is_empty() {
            ResponseAction::Allow
        } else {
            ResponseAction::ModifyHeaders(changes)
        }
    }

    /// Whether [`Self::on_document`] can add something to a document.
    pub fn changes_documents(&self) -> bool {
        self.modules()
            .iter()
            .any(|hooks| hooks.document_hook.is_some() || !hooks.scripts.is_empty())
    }

    /// What all modules add to a document.
    pub fn on_document(&self, document: &Document<'_>) -> Additions {
        let mut additions = Additions::default();
        for hooks in self.modules().iter() {
            if !hooks.may_see(document.url) {
                continue;
            }
            if let Some(hook) = &hooks.document_hook {
                let injection = hooks.watch(hook, |hook| hook.on_document(document));
                additions.styles.extend(injection.styles);
                let scripts = injection.scripts.into_iter();
                additions
                    .scripts
                    .extend(scripts.map(|script| (script, RunAt::DocumentStart)));
            }
            for stored in hooks
                .scripts
                .values()
                .filter(|stored| stored.fits(document))
            {
                if !stored.style.is_empty() {
                    additions.styles.push(stored.style.clone());
                }
                if stored.rules.world == ScriptWorld::Page && !stored.script.is_empty() {
                    let script = (stored.script.clone(), stored.rules.run_at);
                    additions.scripts.push(script);
                }
            }
        }
        additions
    }

    /// The scripts that need an environment of their own.
    pub fn isolated_scripts(&self) -> Vec<IsolatedScript> {
        let modules = self.modules();
        let scripts = modules.iter().flat_map(|hooks| {
            let scripts = hooks.scripts.values().filter(|stored| {
                stored.rules.world == ScriptWorld::Isolated && !stored.script.is_empty()
            });
            scripts.map(|stored| IsolatedScript {
                module: hooks.module.clone(),
                script: stored.script.clone(),
                run_at: stored.rules.run_at,
                matches: [hooks.sites.clone(), stored.rules.matches.clone().into()],
                excludes: stored.rules.excludes.clone().into(),
            })
        });
        scripts.collect()
    }

    pub(crate) fn add(&self, module: Arc<str>, sites: Arc<[UrlPattern]>) {
        self.change(|modules| {
            modules.push(Hooks {
                module,
                sites,
                filter: None,
                wants_responses: false,
                document_hook: None,
                scripts: BTreeMap::new(),
            });
        });
    }

    /// Changes the part of one module.
    pub(crate) fn update<T>(
        &self,
        module: &str,
        change: impl FnOnce(&mut Hooks) -> T,
    ) -> Option<T> {
        self.change(|modules| {
            let mut modules = modules.iter_mut();
            modules.find(|hooks| *hooks.module == *module).map(change)
        })
    }

    fn change<T>(&self, change: impl FnOnce(&mut Vec<Hooks>) -> T) -> T {
        let mut current = self.modules.write().unwrap_or_else(PoisonError::into_inner);
        let mut next = Vec::clone(&current);
        let result = change(&mut next);
        *current = Arc::new(next);
        result
    }

    fn modules(&self) -> Arc<Vec<Hooks>> {
        let modules = self.modules.read().unwrap_or_else(PoisonError::into_inner);
        modules.clone()
    }
}

impl Hooks {
    pub(crate) fn set_filter(&mut self, filter: Option<Arc<dyn RequestFilter>>) {
        self.filter = filter.map(|filter| Arc::new(Guarded::new(filter)));
        let filter = self.filter.as_ref();
        self.wants_responses = filter.is_some_and(|filter| filter.wants_responses());
    }

    pub(crate) fn set_document_hook(&mut self, hook: Option<Arc<dyn DocumentHook>>) {
        self.document_hook = hook.map(|hook| Arc::new(Guarded::new(hook)));
    }

    pub(crate) fn add_script(&mut self, script: PageScript) {
        let stored = StoredScript {
            script: script.script.as_str().into(),
            style: script.style.as_str().into(),
            rules: script,
        };
        self.scripts
            .insert(stored.rules.id.clone(), Arc::new(stored));
    }

    /// Returns whether there was such a script.
    pub(crate) fn remove_script(&mut self, id: &str) -> bool {
        self.scripts.remove(id).is_some()
    }

    /// Undoes everything, because the module has ended.
    pub(crate) fn clear(&mut self) {
        self.set_filter(None);
        self.document_hook = None;
        self.scripts.clear();
    }

    fn may_see(&self, address: &str) -> bool {
        matches_any(&self.sites, address)
    }

    /// Calls a hook, and reports the call in which it breaks.
    fn watch<H: ?Sized, T>(&self, hook: &Guarded<H>, call: impl FnOnce(&Guarded<H>) -> T) -> T {
        let had_failed = hook.has_failed();
        let result = call(hook);
        if !had_failed && hook.has_failed() {
            error!(module = %self.module, "a hook for web pages panicked and is switched off");
        }
        result
    }
}

impl StoredScript {
    fn fits(&self, document: &Document<'_>) -> bool {
        (document.main_frame || self.rules.all_frames)
            && matches_any(&self.rules.matches, document.url)
            && !matches_any(&self.rules.excludes, document.url)
    }
}

pub(crate) fn matches_any(patterns: &[UrlPattern], address: &str) -> bool {
    patterns.iter().any(|pattern| pattern.matches(address))
}

/// The page that is responsible for a request.
fn page_address<'a>(request: &Request<'a>) -> &'a str {
    match (request.kind, request.initiator) {
        (ResourceKind::Document, _) | (_, None) => request.url,
        (_, Some(initiator)) => initiator,
    }
}

fn stronger(first: RequestAction, second: RequestAction) -> RequestAction {
    let rank = |action: &RequestAction| match action {
        RequestAction::Block => 4,
        RequestAction::Respond(_) => 3,
        RequestAction::Redirect(_) => 2,
        RequestAction::ModifyHeaders(_) => 1,
        _ => 0,
    };
    match (first, second) {
        (RequestAction::ModifyHeaders(mut changes), RequestAction::ModifyHeaders(more)) => {
            changes.extend(more);
            RequestAction::ModifyHeaders(changes)
        }
        (first, second) if rank(&second) > rank(&first) => second,
        (first, _) => first,
    }
}

#[cfg(test)]
mod tests;
