//! Websites that the address bar completes while someone types their name.

use meow_ui_protocol::{PageAddress, SuggestionKind, TabId, UiEvent};

use super::{ADDRESS_BAR, list::Candidate};
use crate::{
    WindowId, address,
    completion::Typed,
    engine::Engine,
    history::{KnownPage, Question},
    profile::{Profile, history::is_worth_keeping},
    query::{Query, after_www, bare},
};

impl<E: Engine> Profile<E> {
    /// What the history has to answer.
    pub(super) fn question_for(&self, text: &str, completes: bool) -> Question {
        let query = Query::new(text);
        let completes = completes && self.data.settings.get().search.completes;
        let typed = Typed::new(text).filter(|_| completes);
        let mut bookmarks = Vec::new();
        if let Some(typed) = &typed {
            let fitting = self
                .bookmarks
                .suggest(&query)
                .map(|(_, address, _)| address);
            let fitting = fitting.filter(|address| typed.missing(address).is_some());
            bookmarks.extend(fitting.map(str::to_owned));
        }
        Question {
            query,
            typed,
            bookmarks,
        }
    }

    /// The entry that opens the completed address.
    pub(super) fn completed(&self, query: &Query, page: KnownPage) -> Candidate {
        let mut bookmarks = self.bookmarks.suggest(query);
        let bookmark = bookmarks.find(|(_, address, _)| bare(address) == bare(&page.address));
        match bookmark {
            Some((title, _, icon)) => Candidate {
                kind: SuggestionKind::Bookmark,
                title: title.to_owned(),
                icon: icon
                    .map(str::to_owned)
                    .or(page.icon.map(|icon| icon.to_string())),
                address: page.address,
                tab: None,
            },
            None => Candidate::of_page(page),
        }
    }

    pub(super) fn open_completed(&mut self, window: WindowId, tab: TabId, url: &PageAddress) {
        self.end_suggestions(window);
        self.send_to(window, ADDRESS_BAR, &UiEvent::SuggestionChosen);
        if is_worth_keeping(&url.0) {
            // The website may have sent an open tab from there to a page of its own.
            let typed_out = address::resolve(after_www(&url.0), self.upgrades());
            self.enter_typed(tab, &url.0, typed_out.as_deref());
        }
    }
}
