//! Searches from the address bar and from pages.

use meow_ui_protocol::{SearchSettings, TabId, UiEvent};

use super::Profile;
use crate::{address, engine::Engine, search::Search, tabs::Place};

impl<E: Engine> Profile<E> {
    pub(super) fn search_engine(&self) -> Search<'_> {
        Search::new(&self.data.settings.get().search)
    }

    /// Opens what the user typed into the address bar.
    pub(super) fn open_input(&mut self, tab: TabId, input: &str) {
        if input.trim().is_empty() {
            return;
        }
        let address = address::resolve(input, self.upgrades());
        let address = address.unwrap_or_else(|| self.search_engine().address(input));
        self.enter(tab, &address);
    }

    /// The entry in the context menu of pages.
    pub(crate) fn search_title(&self, selection: &str) -> String {
        self.search_engine().title(selection, &self.language())
    }

    /// The user searches for what is selected on a page.
    pub(super) fn search_from_page(&mut self, tab: TabId, terms: &str) {
        let address = self.search_engine().address(terms);
        if let Some(window) = self.window_of(tab) {
            self.open_tab(window, &address, Place::After(tab), true);
        }
    }

    pub(super) fn set_search_settings(&mut self, mut search: SearchSettings) {
        search.suggests &= !self.is_temporary();
        self.data
            .settings
            .update(|settings| settings.search = search.clone());
        self.emit_to_all(&UiEvent::SearchSettingsChanged { settings: search });
    }
}
