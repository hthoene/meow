//! Warnings before a page opens.

use std::time::Duration;

names! {
    /// Why a website is dangerous.
    #[derive(Default)]
    pub enum Threat {
        /// It is harmful in some way that is not known more precisely.
        #[default]
        Harmful = "harmful",
        /// It imitates another website to get passwords or money.
        Phishing = "phishing",
        /// It spreads malicious programs.
        Malware = "malware",
    }
}

/// A page that is about to open in a tab or frame. Borrowed from the browser, nothing is copied.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub struct Visit<'a> {
    /// Full address.
    pub url: &'a str,
    /// Host of [`Self::url`], in lower case.
    pub host: &'a str,
    /// It is the page itself, not a frame in it.
    pub main_frame: bool,
}

redacted_debug!(Visit<'_>);

impl<'a> Visit<'a> {
    /// Describes a visit. The remaining fields start as an ordinary page and are set directly.
    pub fn new(url: &'a str, host: &'a str) -> Self {
        Self {
            url,
            host,
            main_frame: true,
        }
    }
}

record! {
    /// Keeps a page from opening until the user decides about it.
    pub struct Warning {
        /// Domain of the dangerous website. If the user continues, no warning for this domain appears again.
        site: String,
        /// Why it is dangerous.
        threat: Threat,
        ;
        /// Name of the list that contains it. Empty for one the user added.
        source: String,
        /// How long the user's decision to continue applies. It always ends with Meow, which is also what
        /// nothing means.
        continue_for: Option<Duration>,
    }
}

/// Decides whether the user is warned about a page, before anything of it loads.
///
/// The browser asks for every page in a tab or frame and after every redirect, on the thread that also draws
/// the interface. An implementation must therefore not lock, wait or do I/O. Swap a rebuilt guard in with
/// [`Network::set_navigation_guard`](crate::network::Network::set_navigation_guard) instead of changing it
/// behind a lock.
///
/// A page in a tab is replaced by the warning, on which the user can go back or continue. A page in a frame
/// just does not load. Only modules built into Meow can use it.
pub trait NavigationGuard: Send + Sync {
    /// Returns a warning, or nothing if the page may open.
    fn check(&self, visit: &Visit<'_>) -> Option<Warning>;
}
