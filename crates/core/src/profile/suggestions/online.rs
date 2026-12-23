//! Suggestions from the search engine, if the user wants them.

use meow_module_api::network::{FetchId, FetchRequest, FetchResult};
use meow_ui_protocol::SearchEngine;

use super::list::add_searches;
use crate::{Kept, WindowId, address, engine::Engine, profile::Profile, search};

const MAX_ANSWER_BYTES: u64 = 64 * 1024;
/// Modules count their requests from zero.
const FIRST_REQUEST: u64 = 1 << 63;

impl<E: Engine> Profile<E> {
    pub(super) fn asks_search_engine(&self) -> bool {
        let search = &self.data.settings.get().search;
        // It is not known how to ask others.
        search.suggests && search.engine != SearchEngine::Own && !self.is_temporary()
    }

    /// Sends what the user has typed so far, unless it is an address.
    pub(super) fn ask_search_engine(&mut self, window: WindowId, text: &str) -> Option<FetchId> {
        self.stop_asking(window);
        if !self.asks_search_engine() || address::resolve(text, self.upgrades()).is_some() {
            return None;
        }
        let address = self.search_engine().suggestions(text)?;
        self.last_suggestion_request += 1;
        let id = FetchId::from_raw(FIRST_REQUEST + self.last_suggestion_request);
        let request = FetchRequest::new(address).max_size(Some(MAX_ANSWER_BYTES));
        // No website may pass it on to another one.
        let sites = Vec::new().into();
        self.engine()
            .fetch(self.id(), id, request, sites, Kept::default());
        Some(id)
    }

    pub(super) fn stop_asking(&mut self, window: WindowId) {
        let suggesting = self.suggesting(window);
        if let Some(request) = suggesting.and_then(|suggesting| suggesting.request.take()) {
            self.engine().cancel_fetch(self.id(), request);
        }
    }

    /// Returns the result if it belongs to a module.
    pub(in crate::profile) fn receive_searches(
        &mut self,
        result: FetchResult,
    ) -> Option<FetchResult> {
        if result.id.raw() < FIRST_REQUEST {
            return Some(result);
        }
        let mut windows = self.windows.iter_mut();
        let (window, suggesting) = windows.find_map(|window| {
            let suggesting = window.suggesting.as_mut()?;
            (suggesting.request == Some(result.id)).then_some((window.id, suggesting))
        })?;
        suggesting.request = None;
        let response = result
            .outcome
            .ok()
            .filter(|response| response.status == 200)?;
        suggesting.searches = search::read_suggestions(&response.body);
        if let Some(list) = &mut suggesting.list {
            add_searches(list, &suggesting.searches);
            self.send_suggestions(window);
        }
        None
    }
}
