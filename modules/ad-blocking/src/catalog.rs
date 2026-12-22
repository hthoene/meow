//! The filter lists users can choose from, and the scripts the lists refer to.

/// When a list is in use, apart from its own switch.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// While advertising is blocked.
    Ads,
    /// While trackers are blocked.
    Trackers,
    /// While either is blocked.
    Support,
    /// Always.
    Extra,
}

pub(crate) struct FilterList {
    /// Name of the setting that switches it.
    pub(crate) key: &'static str,
    pub(crate) purpose: Purpose,
    pub(crate) title: &'static str,
    pub(crate) description: &'static str,
    pub(crate) enabled: bool,
    /// Switched on at the first start if Meow speaks this language.
    pub(crate) language: Option<&'static str>,
    pub(crate) sources: &'static [Source],
}

pub(crate) struct Source {
    pub(crate) id: &'static str,
    pub(crate) url: &'static str,
    /// Its rules may use scripts that can change cookies and responses.
    pub(crate) trusted: bool,
}

impl FilterList {
    const fn new(
        key: &'static str,
        purpose: Purpose,
        (title, description): (&'static str, &'static str),
        sources: &'static [Source],
    ) -> Self {
        Self {
            key,
            purpose,
            title,
            description,
            enabled: true,
            language: None,
            sources,
        }
    }

    const fn optional(mut self) -> Self {
        self.enabled = false;
        self
    }

    const fn for_language(mut self, language: &'static str) -> Self {
        self.language = Some(language);
        self.optional()
    }
}

const fn source(id: &'static str, url: &'static str) -> Source {
    Source {
        id,
        url,
        trusted: false,
    }
}

const fn trusted(id: &'static str, url: &'static str) -> Source {
    Source {
        id,
        url,
        trusted: true,
    }
}

pub(crate) const LISTS: &[FilterList] = &[
    FilterList::new(
        "list-easylist",
        Purpose::Ads,
        ("EasyList", "Advertising on international websites"),
        &[source("easylist", "https://easylist.to/easylist/easylist.txt")],
    ),
    FilterList::new(
        "list-ublock",
        Purpose::Ads,
        (
            "uBlock filters",
            "Advertising that other lists miss, for example in videos",
        ),
        &[
            trusted("ublock-ads", "https://ublockorigin.github.io/uAssets/filters/filters.min.txt"),
            trusted("ublock-quick-fixes", "https://ublockorigin.github.io/uAssets/filters/quick-fixes.min.txt"),
        ],
    ),
    FilterList::new(
        "list-easyprivacy",
        Purpose::Trackers,
        ("EasyPrivacy", "Trackers on international websites"),
        &[source("easyprivacy", "https://easylist.to/easylist/easyprivacy.txt")],
    ),
    FilterList::new(
        "list-ublock-privacy",
        Purpose::Trackers,
        ("uBlock privacy filters", "Trackers that other lists miss"),
        &[trusted("ublock-privacy", "https://ublockorigin.github.io/uAssets/filters/privacy.min.txt")],
    ),
    FilterList::new(
        "list-link-cleaning",
        Purpose::Trackers,
        (
            "Clean links",
            "Removes tracking codes from the addresses of links",
        ),
        &[trusted("link-cleaning", "https://ublockorigin.github.io/uAssets/filters/privacy-removeparam.txt")],
    ),
    FilterList::new(
        "list-compatibility",
        Purpose::Support,
        (
            "Compatibility",
            "Corrects rules of other lists that break websites",
        ),
        &[trusted("ublock-unbreak", "https://ublockorigin.github.io/uAssets/filters/unbreak.min.txt")],
    ),
    FilterList::new(
        "list-harmful",
        Purpose::Support,
        ("Harmful websites", "Content from known fraudulent websites"),
        &[trusted("ublock-badware", "https://ublockorigin.github.io/uAssets/filters/badware.min.txt")],
    ),
    FilterList::new(
        "list-cookie-notices",
        Purpose::Extra,
        ("Cookie notices", "Hides requests to accept cookies"),
        &[
            source("easylist-cookies", "https://ublockorigin.github.io/uAssets/thirdparties/easylist-cookies.txt"),
            trusted("ublock-cookies", "https://ublockorigin.github.io/uAssets/filters/annoyances-cookies.txt"),
        ],
    )
    .optional(),
    FilterList::new(
        "list-social",
        Purpose::Extra,
        ("Social networks", "Hides buttons and content of social networks on other websites"),
        &[source("easylist-social", "https://ublockorigin.github.io/uAssets/thirdparties/easylist-social.txt")],
    )
    .optional(),
    FilterList::new(
        "list-annoyances",
        Purpose::Extra,
        ("Annoyances", "Hides pop-ups, requests to subscribe and the like"),
        &[
            source("easylist-annoyances", "https://ublockorigin.github.io/uAssets/thirdparties/easylist-annoyances.txt"),
            trusted("ublock-annoyances", "https://ublockorigin.github.io/uAssets/filters/annoyances.min.txt"),
        ],
    )
    .optional(),
    FilterList::new(
        "list-german",
        Purpose::Ads,
        ("German websites", "EasyList Germany"),
        &[source("german", "https://easylist.to/easylistgermany/easylistgermany.txt")],
    )
    .for_language("de"),
    FilterList::new(
        "list-french",
        Purpose::Ads,
        ("French websites", "AdGuard French"),
        &[source("french", "https://filters.adtidy.org/extension/ublock/filters/16.txt")],
    )
    .for_language("fr"),
    FilterList::new(
        "list-italian",
        Purpose::Ads,
        ("Italian websites", "EasyList Italy"),
        &[source("italian", "https://easylist-downloads.adblockplus.org/easylistitaly.txt")],
    )
    .for_language("it"),
    FilterList::new(
        "list-spanish",
        Purpose::Ads,
        ("Spanish websites", "EasyList Spanish"),
        &[source("spanish", "https://easylist-downloads.adblockplus.org/easylistspanish.txt")],
    )
    .for_language("es"),
    FilterList::new(
        "list-dutch",
        Purpose::Ads,
        ("Dutch websites", "AdGuard Dutch"),
        &[source("dutch", "https://filters.adtidy.org/extension/ublock/filters/8.txt")],
    )
    .for_language("nl"),
    FilterList::new(
        "list-polish",
        Purpose::Ads,
        ("Polish websites", "Official Polish filters"),
        &[source("polish", "https://raw.githubusercontent.com/MajkiIT/polish-ads-filter/master/polish-adblock-filters/adblock.txt")],
    )
    .for_language("pl"),
];

/// A file with one fixed content.
pub(crate) struct PinnedFile {
    /// Changes with the content, so that a new version is downloaded.
    pub(crate) id: &'static str,
    pub(crate) url: &'static str,
    pub(crate) sha256: &'static str,
}

/// Functions that rules can start in a page. Their content is fixed, because it runs in web pages: nobody
/// can slip in other code by changing the file on the server.
pub(crate) const PAGE_SCRIPTS: PinnedFile = PinnedFile {
    id: "page-scripts-3.0.1",
    url: "https://cdn.jsdelivr.net/npm/@adguard/scriptlets@3.0.1/dist/scriptlets.corelibs.json",
    sha256: "de987bd6133f6cf6840d555ac655cef299e75b24885ab78ed4f4cdfd7eed782b",
};

/// Harmless replacements for blocked files that websites cannot do without.
pub(crate) const REPLACEMENTS: PinnedFile = PinnedFile {
    id: "replacements-3.0.1",
    url: "https://cdn.jsdelivr.net/npm/@adguard/scriptlets@3.0.1/dist/redirects.json",
    sha256: "7a3e03ce353d9baddb045fa1ab56149f476fafd068b1b4100b385e8696fb8c46",
};
