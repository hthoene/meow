//! Compares each page with the lists.

use std::{sync::Arc, time::Duration};

use meow_module_api::navigation::{NavigationGuard, Threat, Visit, Warning};
use meow_module_lists::{Sites, with_parents};

use crate::domains::{Domains, hash};

/// A list in use.
#[derive(Clone)]
pub(crate) struct LoadedList {
    pub(crate) name: String,
    pub(crate) threat: Threat,
    pub(crate) domains: Arc<Domains>,
}

pub(crate) struct Guard {
    pub(crate) lists: Vec<LoadedList>,
    pub(crate) allowed_sites: Sites,
    pub(crate) continue_for: Option<Duration>,
}

impl NavigationGuard for Guard {
    fn check(&self, visit: &Visit<'_>) -> Option<Warning> {
        if !visit.url.starts_with("http") {
            return None;
        }
        // A dot at the end leads to the same website.
        let host = visit.host.trim_end_matches('.');
        if self.allowed_sites.contains(host) {
            return None;
        }
        let domains: Vec<_> = with_parents(host)
            .map(|domain| (domain, hash(domain)))
            .collect();
        // The largest listed part of the website comes first, so that one decision covers all of it.
        let mut domains = domains.iter().rev();
        domains.find_map(|(domain, hash)| {
            let mut lists = self.lists.iter();
            let list = lists.find(|list| list.domains.contains(*hash))?;
            let warning = Warning::new(*domain, list.threat).source(&*list.name);
            Some(warning.continue_for(self.continue_for))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard(allowed: &[&str]) -> Guard {
        let list = |name: &str, threat, domains: &[&str]| LoadedList {
            name: name.to_owned(),
            threat,
            domains: Arc::new(domains.iter().copied().collect()),
        };
        let allowed: Vec<String> = allowed.iter().map(|site| (*site).to_owned()).collect();
        Guard {
            lists: vec![
                list(
                    "first",
                    Threat::Phishing,
                    &["login.bad.example", "bank.example"],
                ),
                list("second", Threat::Harmful, &["bad.example", "bank.example"]),
            ],
            allowed_sites: Sites::new(&allowed),
            continue_for: None,
        }
    }

    fn check(guard: &Guard, url: &str) -> Option<(String, String)> {
        let host = url.split('/').nth(2).unwrap();
        let warning = guard.check(&Visit::new(url, host))?;
        Some((warning.site, warning.source))
    }

    #[test]
    fn a_listed_domain_covers_its_subdomains_only() {
        let guard = guard(&[]);
        let found = |site: &str, list: &str| Some((site.to_owned(), list.to_owned()));

        for host in ["bad.example", "bad.example.", "login.bad.example"] {
            let url = format!("https://{host}/a?b");
            assert_eq!(
                check(&guard, &url),
                found("bad.example", "second"),
                "{host}"
            );
        }
        assert_eq!(
            check(&guard, "http://bank.example/"),
            found("bank.example", "first")
        );
        assert_eq!(check(&guard, "https://notbad.example/"), None);
        assert_eq!(check(&guard, "https://example/"), None);
        assert_eq!(check(&guard, "meow://bad.example/"), None);
    }

    #[test]
    fn exceptions_of_the_user_come_first() {
        let guard = guard(&["login.bad.example"]);

        assert_eq!(check(&guard, "https://login.bad.example/"), None);
        assert!(check(&guard, "https://bad.example/").is_some());
    }
}
