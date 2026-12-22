//! German texts of the manifest.

use meow_module_api::Translation;

pub(crate) fn german() -> Translation {
    let texts = TEXTS
        .iter()
        .map(|(english, german)| ((*english).to_owned(), (*german).to_owned()));
    Translation::new("de").texts(texts.collect::<std::collections::BTreeMap<_, _>>())
}

const TEXTS: &[(&str, &str)] = &[
    ("Ad and tracker blocking", "Werbe- und Trackerblocker"),
    (
        "Blocks advertising and trackers on websites.",
        "Blockiert Werbung und Tracker auf Websites.",
    ),
    (
        "Block or allow ads on the current website",
        "Werbung auf der aktuellen Website blockieren oder erlauben",
    ),
    (
        "Ads are blocked. Click to allow them on this website.",
        "Werbung wird blockiert. Klicken, um sie auf dieser Website zu erlauben.",
    ),
    (
        "Ads are allowed on this website. Click to block them.",
        "Werbung ist auf dieser Website erlaubt. Klicken, um sie zu blockieren.",
    ),
    (
        "Update filter lists now",
        "Filterlisten jetzt aktualisieren",
    ),
    ("Block ads and trackers", "Werbung und Tracker blockieren"),
    (
        "Turns the whole protection on or off.",
        "Schaltet den gesamten Schutz ein oder aus.",
    ),
    ("Block ads", "Werbung blockieren"),
    (
        "Uses the filter lists against advertising.",
        "Verwendet die Filterlisten gegen Werbung.",
    ),
    ("Block trackers", "Tracker blockieren"),
    (
        "Uses the filter lists against services that follow you across websites.",
        "Verwendet die Filterlisten gegen Dienste, die dich über Websites hinweg verfolgen.",
    ),
    (
        "Hide leftover elements",
        "Übrig gebliebene Elemente ausblenden",
    ),
    (
        "Removes empty spaces and ads that are part of the page itself.",
        "Entfernt leere Flächen und Werbung, die zur Seite selbst gehört.",
    ),
    ("Use page scripts", "Skripte in Seiten verwenden"),
    (
        "Needed against ads in videos and against websites that refuse ad blockers.",
        "Nötig gegen Werbung in Videos und gegen Websites, die Werbeblocker aussperren.",
    ),
    ("Allowed websites", "Erlaubte Websites"),
    (
        "Nothing is blocked on these websites and their subdomains, for example example.com.",
        "Auf diesen Websites und ihren Subdomains wird nichts blockiert, zum Beispiel example.com.",
    ),
    ("Filter lists", "Filterlisten"),
    ("EasyList", "EasyList"),
    (
        "Advertising on international websites",
        "Werbung auf internationalen Websites",
    ),
    ("uBlock filters", "uBlock-Filter"),
    (
        "Advertising that other lists miss, for example in videos",
        "Werbung, die anderen Listen entgeht, zum Beispiel in Videos",
    ),
    ("EasyPrivacy", "EasyPrivacy"),
    (
        "Trackers on international websites",
        "Tracker auf internationalen Websites",
    ),
    ("uBlock privacy filters", "uBlock-Filter für Privatsphäre"),
    (
        "Trackers that other lists miss",
        "Tracker, die anderen Listen entgehen",
    ),
    ("Clean links", "Links bereinigen"),
    (
        "Removes tracking codes from the addresses of links",
        "Entfernt Tracking-Codes aus den Adressen von Links",
    ),
    ("Compatibility", "Kompatibilität"),
    (
        "Corrects rules of other lists that break websites",
        "Korrigiert Regeln anderer Listen, durch die Websites nicht richtig funktionieren",
    ),
    ("Harmful websites", "Schädliche Websites"),
    (
        "Content from known fraudulent websites",
        "Inhalte von bekannten betrügerischen Websites",
    ),
    ("Cookie notices", "Cookie-Hinweise"),
    (
        "Hides requests to accept cookies",
        "Blendet Aufforderungen aus, Cookies zu akzeptieren",
    ),
    ("Social networks", "Soziale Netzwerke"),
    (
        "Hides buttons and content of social networks on other websites",
        "Blendet Knöpfe und Inhalte sozialer Netzwerke auf anderen Websites aus",
    ),
    ("Annoyances", "Störende Elemente"),
    (
        "Hides pop-ups, requests to subscribe and the like",
        "Blendet Pop-ups, Aufforderungen zum Abonnieren und Ähnliches aus",
    ),
    ("German websites", "Deutsche Websites"),
    ("EasyList Germany", "EasyList Germany"),
    ("French websites", "Französische Websites"),
    ("AdGuard French", "AdGuard Französisch"),
    ("Italian websites", "Italienische Websites"),
    ("EasyList Italy", "EasyList Italy"),
    ("Spanish websites", "Spanische Websites"),
    ("EasyList Spanish", "EasyList Spanish"),
    ("Dutch websites", "Niederländische Websites"),
    ("AdGuard Dutch", "AdGuard Niederländisch"),
    ("Polish websites", "Polnische Websites"),
    ("Official Polish filters", "Offizielle polnische Filter"),
    ("Update interval in hours", "Aktualisierung in Stunden"),
    (
        "How often Meow looks for new versions of the filter lists.",
        "Wie oft Meow nach neuen Versionen der Filterlisten sucht.",
    ),
    ("Own filter lists", "Eigene Filterlisten"),
    (
        "Addresses of further filter lists, starting with https://.",
        "Adressen weiterer Filterlisten, beginnend mit https://.",
    ),
    ("Own rules", "Eigene Regeln"),
    (
        "Rules in the syntax of Adblock Plus, for example ||ads.example.com^.",
        "Regeln in der Schreibweise von Adblock Plus, zum Beispiel ||ads.example.com^.",
    ),
];
