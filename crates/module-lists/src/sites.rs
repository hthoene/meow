//! Websites the user excludes.

use std::collections::HashSet;

/// A set of websites. Each entry stands for a domain with all its subdomains.
#[derive(Clone, Default, PartialEq, Eq)]
#[expect(
    missing_debug_implementations,
    reason = "websites of the user must not be printed"
)]
pub struct Sites(HashSet<String>);

impl Sites {
    pub fn new<'a>(entries: impl IntoIterator<Item = &'a String>) -> Self {
        Self(
            entries
                .into_iter()
                .filter_map(|entry| site_of(entry))
                .collect(),
        )
    }

    /// Whether the page with this host is excluded. `host` is in lower case.
    pub fn contains(&self, host: &str) -> bool {
        !self.0.is_empty() && with_parents(host).any(|domain| self.0.contains(domain))
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

/// The entry for what a user may type: a domain, a host or a whole address.
pub fn site_of(entry: &str) -> Option<String> {
    let entry = entry.trim().to_ascii_lowercase();
    let rest = entry.split_once("://").map_or(&*entry, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#', ':']).next()?;
    let host = host.strip_prefix("*.").unwrap_or(host);
    let host = host.strip_prefix("www.").unwrap_or(host).trim_matches('.');
    let valid =
        !host.is_empty() && !host.contains(|sign: char| sign.is_whitespace() || sign == '*');
    valid.then(|| host.to_owned())
}

/// `a.b.c`, `b.c` and `c`.
pub fn with_parents(host: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(host), |domain| {
        domain.split_once('.').map(|(_, parent)| parent)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sites(entry: &str) -> Sites {
        Sites::new([&entry.to_owned()])
    }

    #[test]
    fn an_entry_covers_the_domain_and_its_subdomains_only() {
        let sites = sites("example.com");

        assert!(sites.contains("example.com"));
        assert!(sites.contains("shop.example.com"));
        assert!(!sites.contains("notexample.com"));
        assert!(!sites.contains("com"));
        assert!(!Sites::default().contains("example.com"));
    }

    #[test]
    fn an_entry_can_be_written_in_many_ways() {
        for entry in [
            " Example.com ",
            "www.example.com",
            "*.example.com",
            "https://www.example.com:8080/path?query",
        ] {
            assert!(sites(entry).contains("example.com"), "{entry}");
        }
        for entry in ["", "  ", "*", "two words", "https://"] {
            assert_eq!(site_of(entry), None, "{entry}");
        }
    }
}
