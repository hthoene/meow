//! What modules do to web pages, in the form the threads of the engine use it.

mod hooks;

use std::{
    cell::LazyCell,
    collections::HashMap,
    sync::{Arc, PoisonError, RwLock},
    time::{Duration, Instant},
};

use meow_module_api::{
    UrlPattern,
    navigation::{NavigationGuard, Visit, Warning},
    network::{Request, RequestAction, RequestFilter, ResourceKind, Response, ResponseAction},
    pages::{Document, DocumentHook, DocumentViewer, RunAt, ScriptWorld, View},
};

pub(crate) use self::hooks::{Hooks, matches_any};
use super::{rules::RequestAddress, themes::ActiveTheme};
use crate::Backdrop;

/// The filters, hooks and page scripts of all modules.
///
/// Every request of every page comes through here. A change replaces the whole list, so that readers
/// hold the lock only long enough to take a reference.
#[derive(Default)]
pub struct WebHooks {
    modules: RwLock<Arc<Vec<Hooks>>>,
    /// The websites that the user opens in spite of a warning, and until when. Only in memory, so that
    /// nothing on the disk tells about them.
    continued: RwLock<HashMap<String, Option<Instant>>>,
    theme: Arc<ActiveTheme>,
}

impl std::fmt::Debug for WebHooks {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("WebHooks").finish_non_exhaustive()
    }
}

/// What belongs into a document before it is shown.
#[derive(Default)]
#[expect(missing_debug_implementations, reason = "the content is long")]
pub struct Additions {
    pub styles: Vec<Arc<str>>,
    /// For the page's own environment.
    pub scripts: Vec<(Arc<str>, RunAt)>,
}

/// How a module shows a document instead of the engine.
#[expect(missing_debug_implementations, reason = "the content is long")]
pub struct DocumentView {
    pub view: View,
    /// The colours and the language as JSON, see [`Engine::change_view`](crate::Engine::change_view).
    pub look: String,
    /// What is behind the document before it is shown.
    pub backdrop: Backdrop,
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
    pub(crate) fn new(theme: Arc<ActiveTheme>) -> Self {
        Self {
            theme,
            ..Self::default()
        }
    }

    /// The warning that has to appear instead of a page, unless the user has already seen it.
    pub fn on_navigation(&self, visit: &Visit<'_>) -> Option<Warning> {
        let modules = self.modules();
        let mut concerned = modules.iter().filter(|hooks| hooks.may_see(visit.url));
        concerned.find_map(|hooks| {
            let guard = hooks.guard.as_ref()?;
            let warning = hooks.watch(guard, |guard| guard.check(visit))?;
            (!self.is_continued(&warning.site)).then_some(warning)
        })
    }

    /// Whether pages have to be shown to [`Self::on_navigation`].
    pub fn guards_navigation(&self) -> bool {
        self.modules().iter().any(|hooks| hooks.guard.is_some())
    }

    /// Lets the website of a warning open from now on.
    pub(crate) fn continue_to(&self, site: String, duration: Option<Duration>) {
        let end = duration.and_then(|duration| Instant::now().checked_add(duration));
        let mut continued = self
            .continued
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        continued.insert(site, end);
    }

    fn is_continued(&self, site: &str) -> bool {
        let continued = self
            .continued
            .read()
            .unwrap_or_else(PoisonError::into_inner);
        let end = continued.get(site);
        end.is_some_and(|end| end.is_none_or(|end| Instant::now() < end))
    }

    /// Whether requests have to be shown to [`Self::on_request`].
    pub fn filters_requests(&self) -> bool {
        let modules = self.modules();
        let mut modules = modules.iter();
        modules.any(|hooks| hooks.filter.is_some() || !hooks.rules.is_empty())
    }

    /// Whether responses have to be shown to [`Self::on_response`].
    pub fn filters_responses(&self) -> bool {
        let modules = self.modules();
        let mut modules = modules.iter();
        modules.any(|hooks| hooks.wants_responses || hooks.rules.change_responses())
    }

    /// The decision of all modules about a request.
    pub fn on_request(&self, request: &Request<'_>) -> RequestAction {
        let page = page_address(request);
        let address = LazyCell::new(|| RequestAddress::new(request.url));
        let mut decision = RequestAction::Allow;
        for hooks in self.modules().iter().filter(|hooks| hooks.may_see(page)) {
            if let Some(filter) = &hooks.filter {
                let action = hooks.watch(filter, |filter| filter.on_request(request));
                decision = stronger(decision, action);
            }
            if !hooks.rules.is_empty() {
                decision = stronger(decision, hooks.rules.on_request(request, &address));
            }
        }
        decision
    }

    /// The decision of all modules about a response.
    pub fn on_response(&self, response: &Response<'_>) -> ResponseAction {
        let page = page_address(response.request);
        let address = LazyCell::new(|| RequestAddress::new(response.request.url));
        let mut changes = Vec::new();
        for hooks in self.modules().iter().filter(|hooks| hooks.may_see(page)) {
            let filter = hooks.filter.as_ref().filter(|_| hooks.wants_responses);
            let action =
                filter.map(|filter| hooks.watch(filter, |filter| filter.on_response(response)));
            match action {
                Some(ResponseAction::Block) => return ResponseAction::Block,
                Some(ResponseAction::ModifyHeaders(more)) => changes.extend(more),
                _ => {}
            }
            if hooks.rules.change_responses() {
                changes.extend(hooks.rules.on_response(response.request, &address));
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

    /// Whether documents have to be shown to [`Self::view`].
    pub fn has_viewer(&self) -> bool {
        let modules = self.modules();
        modules.iter().any(|hooks| hooks.document_viewer.is_some())
    }

    /// How to show a document that is not HTML, or nothing if no module wants to.
    pub fn view(&self, document: &Document<'_>) -> Option<DocumentView> {
        let modules = self.modules();
        let mut concerned = modules.iter().filter(|hooks| hooks.may_see(document.url));
        let view = concerned.find_map(|hooks| {
            let viewer = hooks.document_viewer.as_ref()?;
            hooks.watch(viewer, |viewer| viewer.view(document))
        })?;
        Some(DocumentView {
            view,
            look: self.theme.look(),
            backdrop: Backdrop::of(&self.theme.appearance()),
        })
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

    pub(crate) fn add(&self, index: usize, module: Arc<str>, sites: Arc<[UrlPattern]>) {
        self.change(|modules| {
            modules.push(Hooks::new(index, module, sites));
        });
    }

    pub(crate) fn remove(&self, index: usize) {
        self.change(|modules| modules.retain(|hooks| hooks.index != index));
    }

    /// Changes the part of one module.
    pub(crate) fn update<T>(
        &self,
        index: usize,
        change: impl FnOnce(&mut Hooks) -> T,
    ) -> Option<T> {
        self.change(|modules| {
            let mut modules = modules.iter_mut();
            modules.find(|hooks| hooks.index == index).map(change)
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
