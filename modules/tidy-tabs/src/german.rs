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
    ("Tidying up", "Aufräumen"),
    (
        "Tabs that you no longer use move together, fall asleep and close after a while.",
        "Tabs, die du nicht mehr benutzt, rücken zusammen, schlafen ein und schließen sich nach einer Weile.",
    ),
    ("Gather unused tabs", "Unbenutzte Tabs sammeln"),
    (
        "Tabs of the same website share one entry in the tab bar. A click on it lists them.",
        "Tabs derselben Website teilen sich einen Eintrag in der Tab-Leiste. Ein Klick darauf listet sie auf.",
    ),
    (
        "Gather after hours without use",
        "Sammeln nach Stunden ohne Nutzung",
    ),
    (
        "Of a break without Meow, only half an hour counts.",
        "Von einer Pause ohne Meow zählt nur eine halbe Stunde.",
    ),
    ("Put unused tabs to sleep", "Unbenutzte Tabs schlafen legen"),
    (
        "A sleeping tab keeps its place and frees its memory. The page loads again when you look at it. Tabs with sound, a recording, a download or input stay awake.",
        "Ein schlafender Tab bleibt an seinem Platz und gibt seinen Speicher frei. Die Seite lädt neu, sobald du sie ansiehst. Tabs mit Ton, einer Aufnahme, einem Download oder Eingaben bleiben wach.",
    ),
    (
        "Sleep after hours without use",
        "Schlafen nach Stunden ohne Nutzung",
    ),
    (
        "Let pinned tabs sleep too",
        "Auch angeheftete Tabs schlafen lassen",
    ),
    (
        "Pinned mail and chat pages send no notifications while they sleep.",
        "Angeheftete Mail- und Chat-Seiten schicken keine Mitteilungen, solange sie schlafen.",
    ),
    (
        "Keep tabs together that you switch between",
        "Tabs zusammenhalten, zwischen denen du wechselst",
    ),
    (
        "If you go back and forth twice within ten minutes, using one tab also keeps the other for three days.",
        "Gehst du innerhalb von zehn Minuten zweimal hin und her, hält die Nutzung des einen Tabs drei Tage lang auch den anderen.",
    ),
    ("Close unused tabs", "Unbenutzte Tabs schließen"),
    (
        "Tabs stay open if they are visible or pinned, play sound, use the camera, microphone or screen, download something or contain input.",
        "Tabs bleiben offen, wenn sie sichtbar oder angeheftet sind, Ton abspielen, Kamera, Mikrofon oder Bildschirm nutzen, etwas herunterladen oder Eingaben enthalten.",
    ),
    (
        "Close after days without use",
        "Schließen nach Tagen ohne Nutzung",
    ),
    (
        "Longest break that counts, in hours",
        "Längste Pause, die zählt, in Stunden",
    ),
    (
        "A longer break without Meow counts no more than this, so tabs from Friday evening are still there on Monday morning.",
        "Eine längere Pause ohne Meow zählt nicht mehr als das. Tabs vom Freitagabend sind deshalb am Montagmorgen noch da.",
    ),
    (
        "Offer “Undo” for minutes",
        "„Rückgängig“ anbieten, in Minuten",
    ),
    (
        "Appears in the toolbar after tabs were closed, 0 for never. They also stay in “Recently closed”.",
        "Erscheint in der Symbolleiste, nachdem Tabs geschlossen wurden, bei 0 nie. Sie stehen auch unter „Kürzlich geschlossen“.",
    ),
];
