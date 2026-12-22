//! Which websites a list of patterns covers, in a form that people can judge.

use std::collections::BTreeSet;

/// The hosts of patterns such as `https://*.example.org/*`.
#[derive(Default)]
pub(crate) struct SiteAccess {
    is_all: bool,
    hosts: BTreeSet<String>,
}

impl SiteAccess {
    pub(crate) fn add(&mut self, pattern: &str) {
        let host = pattern
            .split_once("://")
            .map(|(_, rest)| rest.split('/').next().unwrap_or(rest));
        match host {
            // A pattern for files has no host.
            None | Some("*" | "") => self.is_all = true,
            // `*.com` covers so much that a list of sites would play it down.
            Some(host) if host.starts_with("*.") && host.matches('.').count() == 1 => {
                self.is_all = true;
            }
            Some(host) => drop(self.hosts.insert(host.to_owned())),
        }
    }

    pub(crate) const fn is_all(&self) -> bool {
        self.is_all
    }

    /// The hosts in alphabetical order. Empty if they are only a part of all.
    pub(crate) fn into_hosts(self) -> Vec<String> {
        if self.is_all {
            return Vec::new();
        }
        self.hosts.into_iter().collect()
    }

    /// What is in this list, but not covered by the other one.
    pub(crate) fn without(self, other: &Self) -> Self {
        if other.is_all {
            return Self::default();
        }
        let is_new = |host: &String| !other.hosts.iter().any(|known| covers(known, host));
        Self {
            is_all: self.is_all,
            hosts: self.hosts.into_iter().filter(is_new).collect(),
        }
    }
}

/// `*.example.org` covers `example.org` as well.
fn covers(known: &str, host: &str) -> bool {
    let domain = known.strip_prefix("*.");
    known == host
        || domain.is_some_and(|domain| {
            let rest = host.strip_suffix(domain);
            rest.is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        })
}
