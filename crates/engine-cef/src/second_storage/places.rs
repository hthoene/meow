//! Where websites keep data in the second storage. Chromium has no list of that, so Meow notes every page and
//! every frame that opens there.

use std::collections::BTreeSet;

use meow_core::Domain;
use serde_json::{Value, json};
use url::Url;

/// One of the places that Chromium keeps apart.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Place {
    /// Such as `https://example.org`.
    pub(super) origin: String,
    /// The key by which Chromium knows it if the document is embedded somewhere.
    key: Option<String>,
    /// The website that the data belongs to, which is the one around an embedded document.
    pub(super) domain: Domain,
}

impl Place {
    /// `around` are the addresses of the documents around it, the closest first. None if the document can
    /// store nothing.
    pub(super) fn new(address: &str, around: &[String]) -> Option<Self> {
        let origin = origin(address)?;
        let own = Domain::of(address)?;
        let page = around.last().map_or(address, String::as_str);
        let domain = Domain::of(page)?;
        let is_foreign = |address: &String| Domain::of(address).as_ref() != Some(&domain);
        let key = if own != domain {
            let scheme = Url::parse(page).ok()?.scheme().to_owned();
            // The number stands for the website of the page.
            Some(format!("{origin}/^0{scheme}://{}", domain.as_str()))
        } else if around.iter().any(is_foreign) {
            // Its own website, but inside of another one.
            Some(format!("{origin}/^31"))
        } else {
            None
        };
        Some(Self {
            origin,
            key,
            domain,
        })
    }

    /// The place of a page that is not embedded.
    pub(super) fn of_page(origin: &str) -> Option<Self> {
        Self::new(origin, &[])
    }

    pub(super) fn is_page(&self) -> bool {
        self.key.is_none()
    }

    /// The command for the developer tools that removes everything there.
    pub(super) fn clear(&self) -> (&'static str, Value) {
        match &self.key {
            None => (
                "Storage.clearDataForOrigin",
                json!({ "origin": self.origin, "storageTypes": "all" }),
            ),
            Some(key) => (
                "Storage.clearDataForStorageKey",
                json!({ "storageKey": key, "storageTypes": "all" }),
            ),
        }
    }
}

fn origin(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.origin().ascii_serialization())
}

/// The origins of the pages that belong to one of the websites.
pub(super) fn origins_of(places: &BTreeSet<Place>, domains: &[Domain]) -> Vec<(Domain, String)> {
    let own = places
        .iter()
        .filter(|place| place.is_page() && domains.contains(&place.domain));
    own.map(|place| (place.domain.clone(), place.origin.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(address: &str, around: &[&str]) -> Option<String> {
        let around: Vec<_> = around.iter().map(|&around| around.to_owned()).collect();
        Place::new(address, &around)?.key
    }

    #[test]
    fn embedded_documents_have_a_place_for_each_page() {
        let page = "https://app.site.example:8443/inbox";
        assert_eq!(key(page, &[]), None);
        assert_eq!(key("https://files.site.example/", &[page]), None);
        assert_eq!(
            key("https://chat.example/widget?a", &[page]).as_deref(),
            Some("https://chat.example/^0https://site.example")
        );
        assert_eq!(
            key(page, &["https://chat.example/", page]).as_deref(),
            Some("https://app.site.example:8443/^31")
        );
        assert_eq!(key("about:blank", &[page]), None);
    }

    #[test]
    fn data_belongs_to_the_website_around() {
        let around = ["https://www.site.example/".to_owned()];
        let place = Place::new("https://chat.example/", &around).unwrap();
        assert_eq!(place.domain.as_str(), "site.example");
        assert!(!place.is_page());
        assert!(Place::new("data:text/html,a", &around).is_none());
    }
}
