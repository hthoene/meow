//! What the address bar suggests while someone types.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{PageAddress, Rect, TabId};

/// What someone typed into the address bar. `Debug` hides it to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct AddressInput(pub String);

impl fmt::Debug for AddressInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AddressInput(..)")
    }
}

/// What the interface asks the core to do with the suggestions of a window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum SuggestionCommand {
    /// Someone types, so the list will be needed soon.
    Prepare,
    /// Asks what fits to the text. The answer is a [`UiEvent::Suggestions`](crate::UiEvent::Suggestions)
    /// with the same number.
    Find {
        /// The one in which something opens.
        tab: TabId,
        number: u32,
        text: AddressInput,
        /// Whether the address bar can add something to the text. Not after someone has deleted a part.
        completes: bool,
        /// The address bar, below which the list appears with the same width.
        place: Rect,
    },
    /// Highlights a suggestion, or what the user typed.
    Select {
        index: Option<u32>,
    },
    /// Opens a suggestion, or what the user typed. The answer is a
    /// [`UiEvent::SuggestionChosen`](crate::UiEvent::SuggestionChosen).
    Choose {
        number: u32,
        index: Option<u32>,
    },
    /// Forgets an earlier search or a visited page, also in the history. The rest comes as a new list.
    Remove {
        number: u32,
        index: u32,
    },
    /// Opens what the address bar has completed. The answer is the same.
    OpenCompleted {
        tab: TabId,
        url: PageAddress,
    },
    Hide,
    /// The page with the list is ready for the first one.
    Describe,
    /// The page has drawn the list with this number and is that high, in CSS pixels.
    Drawn {
        number: u32,
        height: f64,
    },
}

/// The suggestions for a text. `Debug` hides them to keep them out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SuggestionList {
    pub number: u32,
    pub text: AddressInput,
    /// The text with the rest of an address. The first entry opens it.
    pub completed: Option<AddressInput>,
    /// Who searches for the text, or none if it is an address.
    pub search_engine: Option<String>,
    pub entries: Vec<Suggestion>,
    /// The highlighted entry, or none for the text.
    pub selected: Option<u32>,
    /// The icons of the websites as `data:` addresses.
    pub icons: Vec<String>,
}

impl fmt::Debug for SuggestionList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SuggestionList")
            .field("number", &self.number)
            .finish_non_exhaustive()
    }
}

/// `Debug` hides which page it is.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Suggestion {
    pub kind: SuggestionKind,
    /// The title of the page, which can be empty, or the terms of a search.
    pub title: String,
    /// Empty for a search.
    pub url: PageAddress,
    /// Position in [`SuggestionList::icons`].
    pub icon: Option<u32>,
}

impl fmt::Debug for Suggestion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Suggestion({:?}, ..)", self.kind)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum SuggestionKind {
    /// An open tab, which is shown instead of opening its page again.
    Tab,
    Bookmark,
    /// Visited before.
    Page,
    /// From the search engine.
    Search,
    /// What the user searched for in the address bar before.
    EarlierSearch,
}
