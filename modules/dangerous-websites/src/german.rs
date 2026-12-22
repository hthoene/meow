//! German texts of the manifest.

use std::collections::BTreeMap;

use meow_module_api::Translation;

pub(crate) fn german() -> Translation {
    let texts = TEXTS
        .iter()
        .map(|(english, german)| ((*english).to_owned(), (*german).to_owned()));
    Translation::new("de").texts(texts.collect::<BTreeMap<_, _>>())
}

const TEXTS: &[(&str, &str)] = &[
    ("Dangerous websites", "Gefährliche Websites"),
    (
        "Warns you before a website opens that is known for phishing, malware or fraud.",
        "Warnt dich, bevor sich eine Website öffnet, die für Phishing, Schadsoftware oder Betrug bekannt ist.",
    ),
    (
        "Warn about dangerous websites",
        "Vor gefährlichen Websites warnen",
    ),
    (
        "Meow compares each page with the lists on this computer. Nobody learns what you visit.",
        "Meow vergleicht jede Seite auf diesem Computer mit den Listen. Niemand erfährt, was du besuchst.",
    ),
    ("Exceptions", "Ausnahmen"),
    (
        "No warning appears for these websites and their subdomains, for example example.com.",
        "Für diese Websites und ihre Subdomains erscheint keine Warnung, zum Beispiel example.com.",
    ),
    ("“Continue anyway” applies", "„Trotzdem fortfahren“ gilt"),
    (
        "Only for the website you were warned about.",
        "Nur für die Website, vor der du gewarnt wurdest.",
    ),
    ("10 minutes", "10 Minuten"),
    ("1 hour", "1 Stunde"),
    ("Until Meow closes", "Bis Meow beendet wird"),
    ("Lists", "Listen"),
    ("HaGeZi Threat Intelligence", "HaGeZi Threat Intelligence"),
    (
        "Phishing, malware and fraud. The full list is three times as large and finds slightly more.",
        "Phishing, Schadsoftware und Betrug. Die vollständige Liste ist dreimal so groß und findet etwas mehr.",
    ),
    ("Off", "Aus"),
    ("Medium", "Mittel"),
    ("Full", "Vollständig"),
    ("Phishing Army", "Phishing Army"),
    (
        "Recently reported phishing. Free for personal use.",
        "Kürzlich gemeldetes Phishing. Für private Nutzung kostenlos.",
    ),
    ("Own lists", "Eigene Listen"),
    (
        "Addresses of further lists with one domain per line, starting with https://.",
        "Adressen weiterer Listen mit einer Domain pro Zeile, beginnend mit https://.",
    ),
    ("Update interval in hours", "Aktualisierung in Stunden"),
    (
        "New phishing websites appear all the time, so short intervals protect better.",
        "Ständig entstehen neue Phishing-Websites, kurze Abstände schützen deshalb besser.",
    ),
];
