//! The lists users can choose from.

use meow_module_api::navigation::Threat;
use meow_module_lists::with_parents;

/// Services where everybody gets a free website under an own name, such as `my-shop.pages.dev`.
const SHARED_SERVICES: [&str; 47] = [
    "blogspot.com",
    "bolt.host",
    "carrd.co",
    "cpanel.site",
    "duckdns.org",
    "dweb.link",
    "edgeone.app",
    "edgeone.dev",
    "firebaseapp.com",
    "fly.dev",
    "framer.ai",
    "framer.app",
    "framer.media",
    "framer.website",
    "gitbook.io",
    "github.io",
    "gitlab.io",
    "glitch.me",
    "godaddysites.com",
    "jimdosite.com",
    "lovable.app",
    "myclickfunnels.com",
    "mystrikingly.com",
    "netlify.app",
    "notion.site",
    "on-fleek.app",
    "onrender.com",
    "pages.dev",
    "r2.dev",
    "replit.app",
    "square.site",
    "surge.sh",
    "teachable.com",
    "typedream.app",
    "vercel.app",
    "wasmer.app",
    "web.app",
    "webcindario.com",
    "webflow.io",
    "weebly.com",
    "weeblysite.com",
    "wixsite.com",
    "wixstudio.com",
    "wixstudio.io",
    "wordpress.com",
    "workers.dev",
    "zapier.app",
];
/// Listed by mistake: many harmless websites depend on them.
const HARMLESS: [&str; 3] = [
    "checkout.square.site",
    "htmlpreview.github.io",
    "microsoft.github.io",
];

/// Which domains of a list count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Selection {
    All,
    /// Only single websites on [`SHARED_SERVICES`]. Lists of whole domains miss these.
    SharedServices,
}

impl Selection {
    pub(crate) fn includes(self, domain: &str) -> bool {
        self == Self::All
            || with_parents(domain)
                .skip(1)
                .any(|parent| SHARED_SERVICES.contains(&parent))
                && !HARMLESS.contains(&domain)
    }
}

/// A public list of domains.
pub(crate) struct DomainList {
    pub(crate) id: &'static str,
    pub(crate) url: &'static str,
    /// What the warning calls it.
    pub(crate) name: &'static str,
    pub(crate) threat: Threat,
    pub(crate) selection: Selection,
}

const HAGEZI: &str = "HaGeZi Threat Intelligence Feeds";

/// 284,000 domains. It finds less than half as much new phishing as the full one.
pub(crate) const HAGEZI_MEDIUM: DomainList = DomainList {
    id: "hagezi-medium",
    url: "https://raw.githubusercontent.com/hagezi/dns-blocklists/main/wildcard/tif.medium-onlydomains.txt",
    name: HAGEZI,
    threat: Threat::Harmful,
    selection: Selection::All,
};

/// 877,000 domains, without the popular ones that other lists contain by mistake.
pub(crate) const HAGEZI_FULL: DomainList = DomainList {
    id: "hagezi-full",
    url: "https://raw.githubusercontent.com/hagezi/dns-blocklists/main/wildcard/tif-onlydomains.txt",
    name: HAGEZI,
    threat: Threat::Harmful,
    selection: Selection::All,
};

/// 251,000 of its 276,000 entries are on [`SHARED_SERVICES`]. The others include large online shops.
pub(crate) const DESTROYLIST: DomainList = DomainList {
    id: "destroylist-services",
    url: "https://raw.githubusercontent.com/phishdestroy/destroylist/dist/rootlist/community_services_domains.txt",
    name: "Destroylist",
    threat: Threat::Phishing,
    selection: Selection::SharedServices,
};

/// 149,000 domains from reports of phishing, many of them only hours old. Off by default, because some of
/// its sources only allow personal use.
pub(crate) const PHISHING_ARMY: DomainList = DomainList {
    id: "phishing-army",
    url: "https://phishing.army/download/phishing_army_blocklist.txt",
    name: "Phishing Army",
    threat: Threat::Phishing,
    selection: Selection::All,
};

pub(crate) const LISTS: [&DomainList; 4] =
    [&HAGEZI_MEDIUM, &HAGEZI_FULL, &DESTROYLIST, &PHISHING_ARMY];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_single_websites_on_shared_services_are_selected() {
        let includes = |domain| Selection::SharedServices.includes(domain);

        assert!(includes("bank-login.pages.dev"));
        assert!(includes("www.bank-login.pages.dev"));
        for domain in ["pages.dev", "shop.example", "checkout.square.site"] {
            assert!(!includes(domain), "{domain}");
            assert!(Selection::All.includes(domain), "{domain}");
        }
    }
}
