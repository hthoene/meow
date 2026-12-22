//! The lists users can choose from.

use meow_module_api::navigation::Threat;

/// A public list of domains.
pub(crate) struct DomainList {
    pub(crate) id: &'static str,
    pub(crate) url: &'static str,
    /// What the warning calls it.
    pub(crate) name: &'static str,
    pub(crate) threat: Threat,
}

const HAGEZI: &str = "HaGeZi Threat Intelligence Feeds";

/// 289,000 domains. It finds nearly as much phishing as the full one with a third of its size.
pub(crate) const HAGEZI_MEDIUM: DomainList = DomainList {
    id: "hagezi-medium",
    url: "https://raw.githubusercontent.com/hagezi/dns-blocklists/main/wildcard/tif.medium-onlydomains.txt",
    name: HAGEZI,
    threat: Threat::Harmful,
};

/// 880,000 domains.
pub(crate) const HAGEZI_FULL: DomainList = DomainList {
    id: "hagezi-full",
    url: "https://raw.githubusercontent.com/hagezi/dns-blocklists/main/wildcard/tif-onlydomains.txt",
    name: HAGEZI,
    threat: Threat::Harmful,
};

/// 149,000 domains from reports of phishing, many of them only hours old.
pub(crate) const PHISHING_ARMY: DomainList = DomainList {
    id: "phishing-army",
    url: "https://phishing.army/download/phishing_army_blocklist.txt",
    name: "Phishing Army",
    threat: Threat::Phishing,
};

pub(crate) const LISTS: [&DomainList; 3] = [&HAGEZI_MEDIUM, &HAGEZI_FULL, &PHISHING_ARMY];
