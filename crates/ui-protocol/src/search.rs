//! Where the address bar searches.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Finds what is no address.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub enum SearchEngine {
    #[default]
    Google,
    DuckDuckGo,
    Startpage,
    Ecosia,
    Bing,
    /// Uses [`SearchSettings::own_address`]. Until there is one, the default applies.
    Own,
}

/// The settings for searches from the address bar and the context menu of pages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(default, rename_all = "camelCase")]
pub struct SearchSettings {
    pub engine: SearchEngine,
    pub own_address: Option<SearchAddress>,
    /// Whether the search engine gets every letter while the user types, to suggest searches.
    pub suggests: bool,
    /// Whether the address bar adds the rest of a website's address that the user has opened before.
    pub completes: bool,
}

impl Default for SearchSettings {
    fn default() -> Self {
        Self {
            engine: SearchEngine::default(),
            own_address: None,
            suggests: false,
            completes: true,
        }
    }
}

/// The address of a search, with `%s` in the place of the terms. `Debug` hides it to keep it out of logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(try_from = "String")]
#[cfg_attr(test, ts(as = "String"))]
pub struct SearchAddress(String);

impl SearchAddress {
    pub const TERMS: &str = "%s";

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The website without `www.`.
    #[must_use]
    pub fn website(&self) -> &str {
        let rest = self.0.split_once("://").map_or("", |(_, rest)| rest);
        let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
        host.strip_prefix("www.").unwrap_or(host)
    }
}

impl TryFrom<String> for SearchAddress {
    type Error = InvalidSearchAddress;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let mut schemes = ["https://", "http://"].into_iter();
        let rest = schemes.find_map(|scheme| value.strip_prefix(scheme));
        let is_valid = rest.is_some_and(|rest| {
            let host_length = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            // The terms must not decide which website gets them.
            host_length > 0 && rest.find(Self::TERMS).is_some_and(|at| at > host_length)
        });
        if is_valid && !value.contains(char::is_whitespace) {
            Ok(Self(value))
        } else {
            Err(InvalidSearchAddress)
        }
    }
}

impl fmt::Debug for SearchAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SearchAddress(..)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the address of a search must be one of a website and contain %s")]
pub struct InvalidSearchAddress;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_address_has_a_place_for_the_terms_behind_the_website() {
        let address = |value: &str| SearchAddress::try_from(value.to_owned());
        let known = address("https://www.search.example/find?q=%s&x").unwrap();
        assert_eq!(known.website(), "search.example");
        assert!(address("http://nas:8080/%s").is_ok());
        for invalid in [
            "",
            "search.example/?q=%s",
            "https://search.example/?q=",
            "https://%s.example/",
            "https:///?q=%s",
            "https://search.example/?q=%s a",
            "javascript:alert(%s)",
        ] {
            assert_eq!(address(invalid), Err(InvalidSearchAddress), "{invalid}");
        }
    }
}
