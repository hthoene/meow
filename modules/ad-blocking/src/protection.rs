//! The rules in use, shared between the module, its background work and the browser's threads.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use adblock::Engine;
use meow_module_api::{
    Context, ErrorKind, Result, UrlPattern,
    pages::{PageScript, RunAt},
};
use meow_module_lists::Sites;

use crate::{page_hook::PageHook, request_filter::Filter};

const PAGE_SCRIPT: &str = "elements";

/// What applies to web pages right now.
///
/// The browser gets its own references through the filter and the hook, so it never waits for this lock.
#[derive(Default)]
pub(crate) struct Protection(Mutex<State>);

#[derive(Default)]
struct State {
    engine: Option<Arc<Engine>>,
    /// Identifies the rules that are in use or being compiled.
    fingerprint: Option<String>,
    allowed_sites: Arc<Sites>,
    hide_elements: bool,
}

impl Protection {
    /// The rules, if there are any for elements of pages on this host.
    pub(crate) fn engine_for_elements(&self, host: &str) -> Option<Arc<Engine>> {
        let state = self.state();
        let applies = state.hide_elements && !state.allowed_sites.contains(host);
        state.engine.clone().filter(|_| applies)
    }

    /// Whether anything is blocked at the moment.
    pub(crate) fn is_active(&self) -> bool {
        self.state().engine.is_some()
    }

    /// Announces other rules. Returns whether they have to be provided with [`Self::install`].
    pub(crate) fn expect(&self, fingerprint: &str) -> bool {
        let mut state = self.state();
        if state.fingerprint.as_deref() == Some(fingerprint) {
            return false;
        }
        state.fingerprint = Some(fingerprint.to_owned());
        true
    }

    /// Lets the next [`Self::expect`] ask for the rules again, because they could not be provided.
    pub(crate) fn give_up(&self, fingerprint: &str) {
        let mut state = self.state();
        if state.fingerprint.as_deref() == Some(fingerprint) {
            state.fingerprint = None;
        }
    }

    /// Uses new rules, unless others have been announced since. Returns whether they are in use.
    pub(crate) fn install(
        &self,
        context: &Context,
        fingerprint: &str,
        engine: Engine,
    ) -> Result<bool> {
        let mut state = self.state();
        if state.fingerprint.as_deref() != Some(fingerprint) {
            return Ok(false);
        }
        state.engine = Some(Arc::new(engine));
        state.apply(context)?;
        Ok(true)
    }

    /// Changes everything that does not need other rules.
    pub(crate) fn configure(
        &self,
        context: &Context,
        allowed_sites: Sites,
        hide_elements: bool,
    ) -> Result<()> {
        let mut state = self.state();
        if *state.allowed_sites == allowed_sites && state.hide_elements == hide_elements {
            return Ok(());
        }
        state.allowed_sites = Arc::new(allowed_sites);
        state.hide_elements = hide_elements;
        state.apply(context)
    }

    /// Stops blocking and frees the rules.
    pub(crate) fn remove(&self, context: &Context) -> Result<()> {
        let mut state = self.state();
        state.fingerprint = None;
        if state.engine.take().is_none() {
            return Ok(());
        }
        state.apply(context)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl State {
    fn apply(&self, context: &Context) -> Result<()> {
        let network = context.network()?;
        let pages = context.pages()?;
        let Some(engine) = &self.engine else {
            network.set_filter(None)?;
            pages.set_document_hook(None)?;
            return remove_page_script(context);
        };
        let sites = &self.allowed_sites;
        network.set_filter(Some(Arc::new(Filter::new(engine.clone(), sites.clone()))))?;
        let hook = PageHook::new(engine.clone(), sites.clone(), self.hide_elements);
        pages.set_document_hook(Some(Arc::new(hook)))?;
        if self.hide_elements {
            pages.add_script(self.page_script())
        } else {
            remove_page_script(context)
        }
    }

    fn page_script(&self) -> PageScript {
        let excluded = self.allowed_sites.iter();
        let excluded = excluded.filter_map(|site| format!("*://*.{site}/*").parse().ok());
        PageScript::new(PAGE_SCRIPT, [UrlPattern::all()])
            .excludes(excluded.collect::<Vec<_>>())
            .script(include_str!("page.js"))
            .run_at(RunAt::DocumentStart)
    }
}

/// Removes the script for pages. That there is none is fine.
fn remove_page_script(context: &Context) -> Result<()> {
    match context.pages()?.remove_script(PAGE_SCRIPT) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
