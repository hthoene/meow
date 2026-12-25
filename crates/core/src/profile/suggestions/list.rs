//! The list as its page gets it.

use meow_ui_protocol::{PageAddress, Suggestion, SuggestionKind, SuggestionList, TabId};

use crate::{history::KnownPage, query::Once, tabs::OpenTab};

pub(super) const MAX_ENTRIES: usize = 8;

/// A page before it is in the list.
pub(super) struct Candidate {
    pub(super) kind: SuggestionKind,
    pub(super) title: String,
    pub(super) address: String,
    pub(super) icon: Option<String>,
    pub(super) tab: Option<TabId>,
}

impl Candidate {
    pub(super) fn of_tab(tab: &OpenTab) -> Self {
        Self {
            kind: SuggestionKind::Tab,
            title: tab.shown.title.clone(),
            address: tab.shown.url.clone(),
            icon: tab.shown.icon.clone(),
            tab: Some(tab.id()),
        }
    }

    pub(super) fn of_page(page: KnownPage) -> Self {
        Self {
            kind: SuggestionKind::Page,
            title: page.title,
            address: page.address,
            icon: page.icon.map(|icon| icon.to_string()),
            tab: None,
        }
    }

    pub(super) fn of_search(terms: String) -> Self {
        Self {
            kind: SuggestionKind::EarlierSearch,
            title: terms,
            address: String::new(),
            icon: None,
            tab: None,
        }
    }
}

impl Once {
    /// The first ones that have not been there yet.
    pub(super) fn first(
        &mut self,
        limit: usize,
        candidates: impl Iterator<Item = Candidate>,
    ) -> Vec<Candidate> {
        let new = candidates.filter(|candidate| self.is_new(&candidate.address));
        new.take(limit).collect()
    }
}

/// Shortens the longest of the kinds until all fit into the list. The last one gives way first.
pub(super) fn trim<const N: usize>(mut kinds: [Vec<Candidate>; N], limit: usize) -> Vec<Candidate> {
    while kinds.iter().map(Vec::len).sum::<usize>() > limit {
        if let Some(longest) = kinds.iter_mut().max_by_key(|kind| kind.len()) {
            longest.pop();
        }
    }
    kinds.into_iter().flatten().collect()
}

pub(super) fn add(list: &mut SuggestionList, candidate: Candidate) {
    let icon = candidate.icon.map(|icon| {
        let known = list.icons.iter().position(|known| *known == icon);
        known.unwrap_or_else(|| {
            list.icons.push(icon);
            list.icons.len() - 1
        })
    });
    list.entries.push(Suggestion {
        kind: candidate.kind,
        title: candidate.title,
        url: PageAddress(candidate.address),
        icon: icon.and_then(|icon| u32::try_from(icon).ok()),
    });
}

/// Fills the end of the list, so that nothing moves that the user may be about to choose.
pub(super) fn add_searches(list: &mut SuggestionList, searches: &[String]) {
    let earlier = list.entries.iter();
    let earlier = earlier.filter(|entry| entry.kind == SuggestionKind::EarlierSearch);
    let mut known: Vec<_> = earlier.map(|entry| entry.title.to_lowercase()).collect();
    known.push(list.text.0.trim().to_lowercase());
    let new = searches
        .iter()
        .filter(|terms| !terms.is_empty() && !known.contains(&terms.to_lowercase()));
    let room = MAX_ENTRIES.saturating_sub(list.entries.len());
    list.entries.extend(new.take(room).map(|terms| Suggestion {
        kind: SuggestionKind::Search,
        title: terms.clone(),
        url: PageAddress(String::new()),
        icon: None,
    }));
}
