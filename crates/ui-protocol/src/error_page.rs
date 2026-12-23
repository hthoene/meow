use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Appearance;

/// What the page shows that takes the place of a website which did not open, or not safely. `Debug` hides
/// which one it is.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ErrorPage {
    pub appearance: Appearance,
    /// The host, or the whole address if it has none.
    pub website: String,
    /// The name of the tab. Empty if the page never had one.
    pub title: String,
    pub problem: PageProblem,
    /// What Chromium calls it, for a search or a question to others. Can be empty.
    pub code: String,
}

impl fmt::Debug for ErrorPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ErrorPage")
            .field("problem", &self.problem)
            .field("code", &self.code)
            .finish_non_exhaustive()
    }
}

/// Why a website is not there.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PageProblem {
    /// The computer has no connection. The page loads again by itself.
    Offline,
    /// No website has this name.
    NotFound,
    NoAnswer,
    /// The proxy does not answer.
    Proxy,
    /// The website and Chromium find no encryption that both know.
    Encryption,
    /// The website sends the browser in circles.
    Redirects,
    /// The website answered with this status and nothing to show.
    Status {
        status: u16,
    },
    /// An extension or a module does not let the page open.
    Blocked,
    /// A file of this computer does not exist.
    NoFile,
    /// The page is the answer to a form, which would have to be sent again.
    Resend,
    /// Anything else.
    Unknown,
    Certificate {
        flaw: CertificateFlaw,
        /// Whether the user may open the website all the same.
        can_continue: bool,
    },
    /// The website has no encryption.
    Unencrypted,
    /// A form on an encrypted page would be sent without encryption.
    UnencryptedForm,
    /// The process of the page ended by itself.
    Crashed,
    /// The user ended a page that did not respond, and maybe others with it.
    Ended,
}

/// Why a certificate does not prove which website it is.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CertificateFlaw {
    Expired {
        /// Milliseconds since 1970.
        since: f64,
    },
    /// It begins later, or the clock of this computer is wrong.
    WrongTime,
    OtherWebsite,
    UnknownIssuer,
    Revoked,
    Unknown,
}
