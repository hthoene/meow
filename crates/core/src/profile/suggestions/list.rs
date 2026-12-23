//! The list as its page gets it.

use meow_ui_protocol::{PageAddress, Suggestion, SuggestionKind, SuggestionList, TabId};

use crate::tabs::OpenTab;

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
    let typed = list.text.0.trim().to_lowercase();
    let new = searches
        .iter()
        .filter(|terms| !terms.is_empty() && terms.to_lowercase() != typed);
    let room = MAX_ENTRIES.saturating_sub(list.entries.len());
    list.entries.extend(new.take(room).map(|terms| Suggestion {
        kind: SuggestionKind::Search,
        title: terms.clone(),
        url: PageAddress(String::new()),
        icon: None,
    }));
}
