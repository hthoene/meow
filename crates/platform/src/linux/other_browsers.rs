//! Where other browsers store their data.

use std::path::PathBuf;

use meow_ui_protocol::BrowserKind;

use crate::folder;

/// Below the folder for settings. Packages of Flatpak have one of their own.
const IN_SETTINGS: [(BrowserKind, &str, &str); 7] = [
    (BrowserKind::Chrome, "google-chrome", "com.google.Chrome"),
    (BrowserKind::Edge, "microsoft-edge", "com.microsoft.Edge"),
    (
        BrowserKind::Firefox,
        "mozilla/firefox",
        "org.mozilla.firefox",
    ),
    (
        BrowserKind::Brave,
        "BraveSoftware/Brave-Browser",
        "com.brave.Browser",
    ),
    (BrowserKind::Vivaldi, "vivaldi", "com.vivaldi.Vivaldi"),
    (BrowserKind::Chromium, "chromium", "org.chromium.Chromium"),
    (
        BrowserKind::Chromium,
        "chromium",
        "io.github.ungoogled_software.ungoogled_chromium",
    ),
];
/// Below the home folder: where Firefox was until it followed the others, and packages of Snap.
const IN_HOME: [(BrowserKind, &str); 4] = [
    (BrowserKind::Firefox, ".mozilla/firefox"),
    (
        BrowserKind::Firefox,
        ".var/app/org.mozilla.firefox/.mozilla/firefox",
    ),
    (BrowserKind::Firefox, "snap/firefox/common/.mozilla/firefox"),
    (BrowserKind::Chromium, "snap/chromium/common/chromium"),
];

pub(crate) fn other_browsers() -> Vec<(BrowserKind, PathBuf)> {
    let Some(home) = folder("HOME") else {
        return Vec::new();
    };
    let settings = folder("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    let mut places = Vec::new();
    for (kind, path, package) in IN_SETTINGS {
        places.push((kind, settings.join(path)));
        let package = home.join(".var/app").join(package);
        places.push((kind, package.join("config").join(path)));
    }
    places.extend(IN_HOME.map(|(kind, path)| (kind, home.join(path))));
    // Two entries can stand for the same folder.
    places.sort_by_key(|(kind, _)| IN_SETTINGS.iter().position(|(known, ..)| known == kind));
    places.dedup();
    places
}
