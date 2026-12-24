//! German texts of the manifest.

use std::collections::BTreeMap;

use meow_module_api::Translation;

pub(crate) fn german() -> Translation {
    let texts = [
        ("JSON and XML", "JSON und XML"),
        (
            "Shows JSON and XML with colours and line numbers. Parts can be folded, searched and copied.",
            "Zeigt JSON und XML farbig und mit Zeilennummern. Teile lassen sich einklappen, durchsuchen und kopieren.",
        ),
        (
            "Show JSON and XML with colours",
            "JSON und XML farbig anzeigen",
        ),
        (
            "Otherwise they appear as plain text. Pages that are already open stay as they are.",
            "Sonst erscheinen sie als einfacher Text. Bereits geöffnete Seiten bleiben, wie sie sind.",
        ),
    ];
    let texts = texts.map(|(english, german)| (english.to_owned(), german.to_owned()));
    Translation::new("de").texts(BTreeMap::from(texts))
}
