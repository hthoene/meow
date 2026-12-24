use std::fmt;

use serde::{Deserialize, Serialize};

/// A browser whose data Meow can read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum BrowserKind {
    Chrome,
    Edge,
    Firefox,
    Brave,
    Vivaldi,
    Chromium,
}

/// A profile of another browser. The name can be the one of a person, so `Debug` hides it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct OtherProfile {
    /// Only valid until the next [`ImportCommand::FindBrowsers`].
    pub id: u32,
    pub browser: BrowserKind,
    pub name: String,
}

impl fmt::Debug for OtherProfile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OtherProfile")
            .field("id", &self.id)
            .field("browser", &self.browser)
            .finish_non_exhaustive()
    }
}

/// What the interface asks the core to do with the data of other browsers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ImportCommand {
    /// Asks which browsers there are. The answer is an
    /// [`UiEvent::OtherProfilesFound`](crate::UiEvent::OtherProfilesFound).
    FindBrowsers,
    /// Lets the user choose the file with passwords that another browser wrote. An
    /// [`UiEvent::PasswordFileChosen`](crate::UiEvent::PasswordFileChosen) follows.
    ChoosePasswordFile,
    /// Copies data into the profile of the window. Nothing there changes, and nothing is there twice
    /// afterwards. The answer is an [`UiEvent::ImportFinished`](crate::UiEvent::ImportFinished).
    Start {
        /// Where bookmarks and history come from.
        from: Option<u32>,
        bookmarks: bool,
        history: bool,
        /// The ones in the chosen file.
        passwords: bool,
    },
}

/// What became of each kind of data that the user wanted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ImportResult {
    pub bookmarks: Option<Imported>,
    /// Counts pages, not visits.
    pub history: Option<Imported>,
    pub passwords: Option<Imported>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Imported {
    Done {
        /// For passwords, this includes the ones that Meow already had.
        added: u32,
        /// Stayed as they are in Meow. Passwords only count here if they are different.
        kept: u32,
        /// Meow cannot use them.
        left_out: u32,
    },
    Failed {
        problem: ImportProblem,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum ImportProblem {
    /// Another program does not let Meow read the file, or it is gone.
    Unreadable,
    /// The file is not what it should be.
    Damaged,
    TooLarge,
    /// Meow could not keep the data.
    NotStored,
}
