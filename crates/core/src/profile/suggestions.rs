//! What the address bar suggests while someone types: open tabs, bookmarks, earlier searches and visited
//! pages, and new searches if the user wants that.

mod list;
mod online;

use std::collections::HashMap;

use meow_module_api::network::FetchId;
use meow_ui_protocol::{
    AddressInput, Rect, SuggestionCommand, SuggestionKind, SuggestionList, TabId, UiEvent,
};
use tracing::error;

use self::list::{Candidate, MAX_ENTRIES, add, add_searches, trim};
use super::Profile;
use crate::{
    WindowId, address,
    engine::{Engine, SuggestionWindow},
    history::{Forgotten, KnownPage, Request},
    query::{Once, Query, bare, searched_text},
};

const ADDRESS_BAR: &str = "meow://ui/index.html";
const LIST: &str = "meow://ui/suggestions.html";
/// If the search engine gets the rest.
const MAX_OWN_ENTRIES: usize = 5;
/// Of everything but visited pages, so that nothing hides all the rest.
const MAX_OF_A_KIND: usize = 3;

/// What a window suggests at the moment.
pub(crate) struct Suggesting {
    /// The one in which something opens.
    tab: TabId,
    number: u32,
    text: String,
    place: Rect,
    /// The question to the search engine that is on its way.
    request: Option<FetchId>,
    /// From the search engine, as long as the list waits for the history.
    searches: Vec<String>,
    list: Option<SuggestionList>,
    /// The tabs in the list, by their position.
    tabs: HashMap<usize, TabId>,
    selected: Option<u32>,
}

impl<E: Engine> Profile<E> {
    pub(super) fn suggestion_command(&mut self, window: WindowId, command: SuggestionCommand) {
        match command {
            SuggestionCommand::Prepare => {
                self.history.pages.send(Request::Prepare);
                self.engine()
                    .control_suggestions(window, SuggestionWindow::Prepare);
            }
            SuggestionCommand::Find {
                tab,
                number,
                text,
                place,
            } => self.find_suggestions(window, tab, number, text.0, place),
            SuggestionCommand::Select { index } => {
                if let Some(suggesting) = self.suggesting(window) {
                    suggesting.selected = index;
                    let event = UiEvent::SuggestionSelected { index };
                    self.send_to(window, LIST, &event);
                }
            }
            SuggestionCommand::Choose { number, index } => {
                self.choose_suggestion(window, number, index);
            }
            SuggestionCommand::Remove { number, index } => {
                self.remove_suggestion(window, number, index);
            }
            SuggestionCommand::Hide => self.end_suggestions(window),
            SuggestionCommand::Describe => {
                if let Some(suggesting) = self.suggesting(window)
                    && let Some(list) = suggesting.list.clone()
                {
                    let index = suggesting.selected;
                    let list = Box::new(list);
                    self.send_to(window, LIST, &UiEvent::Suggestions { list });
                    self.send_to(window, LIST, &UiEvent::SuggestionSelected { index });
                }
            }
            SuggestionCommand::Drawn { number, height } => {
                let suggesting = self.suggesting(window);
                if let Some(suggesting) = suggesting.filter(|known| known.number == number) {
                    let place = suggesting.place;
                    let shown = SuggestionWindow::Show { place, height };
                    self.engine().control_suggestions(window, shown);
                }
            }
        }
    }

    fn suggesting(&mut self, window: WindowId) -> Option<&mut Suggesting> {
        self.window_mut(window)?.suggesting.as_mut()
    }

    fn find_suggestions(
        &mut self,
        id: WindowId,
        tab: TabId,
        number: u32,
        text: String,
        place: Rect,
    ) {
        if text.trim().is_empty() {
            self.end_suggestions(id);
            return;
        }
        let request = self.ask_search_engine(id, &text);
        let Some(window) = self.window_mut(id) else {
            return;
        };
        window.suggesting = Some(Suggesting {
            tab,
            number,
            text,
            place,
            request,
            searches: Vec::new(),
            list: None,
            tabs: HashMap::new(),
            selected: None,
        });
        let is_loaded = self.history.pages.is_loaded();
        self.ask_history(id);
        // Tabs and bookmarks need not wait for a history that is still loading.
        if !is_loaded {
            self.show_suggestions(id, number, Vec::new(), Vec::new());
        }
    }

    fn ask_history(&mut self, window: WindowId) {
        if let Some(suggesting) = self.suggesting(window) {
            let request = Request::Suggest {
                window,
                number: suggesting.number,
                query: Query::new(&suggesting.text),
            };
            self.history.pages.send(request);
        }
    }

    /// The history has answered.
    pub(super) fn show_suggestions(
        &mut self,
        id: WindowId,
        number: u32,
        pages: Vec<KnownPage>,
        searches: Vec<String>,
    ) {
        let suggesting = self
            .window(id)
            .and_then(|window| window.suggesting.as_ref());
        let Some(suggesting) = suggesting.filter(|known| known.number == number) else {
            return;
        };
        let text = suggesting.text.clone();
        let candidates = self.candidates(&text, suggesting.tab, pages, searches);
        let engine = address::resolve(&text, self.upgrades())
            .is_none()
            .then(|| self.search_engine().name().to_owned());
        let mut list = SuggestionList {
            number,
            text: AddressInput(text),
            search_engine: engine,
            entries: Vec::new(),
            icons: Vec::new(),
        };
        let mut tabs = HashMap::new();
        for candidate in candidates {
            if let Some(tab) = candidate.tab {
                tabs.insert(list.entries.len(), tab);
            }
            add(&mut list, candidate);
        }
        if let Some(suggesting) = self.suggesting(id) {
            // Whatever the user has selected by now stays where it is.
            if suggesting.selected.is_some() {
                return;
            }
            suggesting.tabs = tabs;
            add_searches(&mut list, &suggesting.searches);
            suggesting.list = Some(list);
        }
        self.send_suggestions(id);
    }

    /// Tabs come first, then bookmarks, earlier searches and visited pages, and every page only once.
    fn candidates(
        &self,
        text: &str,
        current: TabId,
        pages: Vec<KnownPage>,
        searches: Vec<String>,
    ) -> Vec<Candidate> {
        let query = Query::new(text);
        let open: Vec<_> = self
            .windows
            .iter()
            .filter(|window| window.closing.is_none())
            .flat_map(|window| window.tabs.all())
            .filter(|tab| tab.id() != current && !tab.shown.url.is_empty())
            .collect();
        let known_tabs: HashMap<_, _> = open
            .iter()
            .rev()
            .map(|tab| (bare(&tab.shown.url), *tab))
            .collect();
        let mut tabs: Vec<_> = open
            .iter()
            .filter(|tab| query.matches(&searched_text(&tab.shown.title, &tab.shown.url)))
            .collect();
        tabs.sort_by_key(|tab| std::cmp::Reverse(tab.last_used()));
        let mut once = Once::default();
        if let Some(tab) = self.tab(current) {
            // The user sees it already.
            once.is_new(&tab.shown.url);
        }
        let mut of_a_kind = |limit: usize, candidates: &mut dyn Iterator<Item = Candidate>| {
            let new = candidates.filter(|candidate| once.is_new(&candidate.address));
            new.take(limit).collect::<Vec<_>>()
        };
        let mut tabs = tabs.into_iter().map(|tab| Candidate::of_tab(tab));
        let tabs = of_a_kind(MAX_OF_A_KIND, &mut tabs);
        let bookmarks = self.bookmarks.suggest(&query);
        let mut bookmarks = bookmarks.map(|(title, address, icon)| Candidate {
            kind: SuggestionKind::Bookmark,
            title: title.to_owned(),
            address: address.to_owned(),
            icon: icon.map(str::to_owned),
            tab: None,
        });
        let bookmarks = of_a_kind(MAX_OF_A_KIND, &mut bookmarks);
        let mut pages = pages.into_iter().map(Candidate::of_page);
        let pages = of_a_kind(MAX_ENTRIES, &mut pages);
        // The first row searches for that already.
        let typed = text.trim().to_lowercase();
        let searches = searches.into_iter();
        let searches = searches.filter(|terms| terms.to_lowercase() != typed);
        let searches = searches.map(Candidate::of_search).take(MAX_OF_A_KIND);
        let limit = if self.asks_search_engine() {
            MAX_OWN_ENTRIES
        } else {
            MAX_ENTRIES
        };
        let mut found = trim([tabs, bookmarks, searches.collect(), pages], limit);
        // Nothing opens twice, even if the tab has another title by now.
        for candidate in &mut found {
            if let Some(tab) = known_tabs.get(bare(&candidate.address)) {
                *candidate = Candidate::of_tab(tab);
            }
        }
        found
    }

    fn send_suggestions(&mut self, window: WindowId) {
        let list = self.suggesting(window).and_then(|known| known.list.clone());
        if let Some(list) = list {
            let event = UiEvent::Suggestions { list: list.into() };
            self.send_to(window, ADDRESS_BAR, &event);
            self.send_to(window, LIST, &event);
        }
    }

    fn send_to(&self, window: WindowId, page: &str, event: &UiEvent) {
        match serde_json::to_string(event) {
            Ok(message) => self.engine().send_to_page(window, page, &message),
            Err(cause) => error!(%cause, "cannot encode the suggestions"),
        }
    }

    fn choose_suggestion(&mut self, window: WindowId, number: u32, index: Option<u32>) {
        let Some(suggesting) = self.suggesting(window) else {
            return;
        };
        // The user has typed something else since then.
        if suggesting.number != number {
            return;
        }
        let tab = suggesting.tab;
        let position = index.and_then(|index| usize::try_from(index).ok());
        let open = position.and_then(|position| suggesting.tabs.get(&position).copied());
        let chosen = position.map(|position| {
            let entry = suggesting.list.as_ref()?.entries.get(position)?;
            Some((entry.title.clone(), entry.url.0.clone()))
        });
        let text = suggesting.text.clone();
        self.end_suggestions(window);
        self.send_to(window, ADDRESS_BAR, &UiEvent::SuggestionChosen);
        match (open, chosen) {
            (Some(open), _) if self.window_of(open).is_some() => self.switch_to(tab, open),
            (_, Some(Some((terms, address)))) if address.is_empty() => {
                self.search_for(tab, &terms);
            }
            (_, Some(Some((_, address)))) => self.enter(tab, &address),
            (_, Some(None)) => {}
            (_, None) => self.open_input(tab, &text),
        }
    }

    fn remove_suggestion(&mut self, window: WindowId, number: u32, index: u32) {
        let suggesting = self.suggesting(window);
        let Some(suggesting) = suggesting.filter(|known| known.number == number) else {
            return;
        };
        let position = usize::try_from(index).unwrap_or(usize::MAX);
        let entries = suggesting.list.iter().flat_map(|list| &list.entries);
        let forgotten = match entries.into_iter().nth(position) {
            Some(entry) if entry.kind == SuggestionKind::EarlierSearch => {
                Forgotten::Search(entry.title.clone())
            }
            Some(entry) if entry.kind == SuggestionKind::Page => {
                Forgotten::Page(entry.url.0.clone())
            }
            _ => return,
        };
        suggesting.selected = None;
        let event = UiEvent::SuggestionSelected { index: None };
        self.send_to(window, ADDRESS_BAR, &event);
        self.send_to(window, LIST, &event);
        self.history.pages.send(Request::Forget(forgotten));
        self.ask_history(window);
    }

    pub(super) fn end_suggestions(&mut self, id: WindowId) {
        self.stop_asking(id);
        let window = self.window_mut(id);
        if window.is_some_and(|window| window.suggesting.take().is_some()) {
            self.engine()
                .control_suggestions(id, SuggestionWindow::Hide);
        }
    }
}
