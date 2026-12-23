use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{Appearance, TabId};

/// What the user looks for on a page. `Debug` hides it to keep it out of logs.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FindText(pub String);

impl fmt::Debug for FindText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FindText(..)")
    }
}

/// The text field of a find bar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FindInput {
    pub text: FindText,
    /// The next character replaces the text. Otherwise it follows behind.
    pub is_selected: bool,
}

/// How often the text is on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FindResult {
    pub count: u32,
    /// The match that stands out, counted from one. Zero as long as the user did not go to one.
    pub current: u32,
}

/// The small area above the page of a tab that searches it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct FindBar {
    pub id: TabId,
    pub appearance: Appearance,
    pub input: FindInput,
    /// None before the first answer of the page.
    pub result: Option<FindResult>,
}

/// What the find bar of a tab asks for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FindCommand {
    /// Asks for the content. The answer is [`UiEvent::FindBar`](crate::UiEvent::FindBar).
    Describe,
    /// The content is there, so the bar can be shown without a flash. It wants this size in CSS pixels
    /// and gets less if the page is narrow.
    Show {
        width: f64,
        height: f64,
    },
    /// The bar is visible with this input and can take keys. It gets the keyboard focus if this is all that
    /// the user typed by now. Otherwise the new content is on its way, after which it asks again.
    Focus {
        input: FindInput,
    },
    /// The user changed the text. The page goes to the first match.
    Search {
        text: FindText,
    },
    Next,
    Previous,
    /// Gives the focus back to the page.
    Close,
}
