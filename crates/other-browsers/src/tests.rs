//! Profiles in `fixtures`, whose databases SQLite 3 wrote with the tables of the browsers. Everything in
//! them is made up.

use std::fs;

use super::*;

const NOW: u64 = 1_000_000_000_000;
const DAY: u64 = 24 * 60 * 60 * 1000;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures")
}

fn profiles(kind: BrowserKind, folder: &Path) -> Vec<Profile> {
    let folder = folder.to_owned();
    find(&[Place { kind, folder }])
}

fn named(kind: BrowserKind, folder: &str, name: &str) -> Profile {
    let mut profiles = profiles(kind, &fixtures().join(folder)).into_iter();
    profiles.find(|profile| profile.name == name).unwrap()
}

fn is_website(address: &str) -> bool {
    address.starts_with("https://")
}

/// One line for each entry, with the number of folders around it.
fn describe(entries: &[Entry], depth: usize, lines: &mut Vec<String>) {
    for Entry { name, content, .. } in entries {
        match content {
            Content::Folder(entries) => {
                lines.push(format!("{depth} {name}/"));
                describe(entries, depth + 1, lines);
            }
            Content::Page { url, icon } => {
                let icon = if icon.is_some() { " with icon" } else { "" };
                lines.push(format!("{depth} {name}: {url}{icon}"));
            }
        }
    }
}

fn bookmarks(profile: &Profile) -> (Vec<String>, u32) {
    let found = profile.bookmarks(is_website).unwrap();
    let mut lines = Vec::new();
    for (part, entries) in &found.parts {
        lines.push(format!("{part:?}"));
        describe(entries, 1, &mut lines);
    }
    (lines, found.left_out)
}

fn history(profile: &Profile) -> Vec<(String, String, Vec<u64>, bool)> {
    let pages = profile.history(NOW - 90 * DAY..=NOW, is_website).unwrap();
    let pages = pages.into_iter();
    let describe = |page: Page| {
        let ago = page.visits.iter().map(|at| NOW - at).collect();
        (page.url, page.title, ago, page.icon.is_some())
    };
    pages.map(describe).collect()
}

fn page(url: &str, title: &str, ago: &[u64], has_icon: bool) -> (String, String, Vec<u64>, bool) {
    (url.to_owned(), title.to_owned(), ago.to_vec(), has_icon)
}

#[test]
fn only_profiles_that_exist_are_found() {
    let names = |kind, folder: &str| {
        let profiles = profiles(kind, &fixtures().join(folder)).into_iter();
        let mut names: Vec<_> = profiles.map(|profile| profile.name).collect();
        names.sort();
        names
    };
    assert_eq!(names(BrowserKind::Chrome, "chrome"), ["Home", "Work"]);
    assert_eq!(names(BrowserKind::Firefox, "firefox"), ["Home", "work"]);
    assert!(names(BrowserKind::Edge, "missing").is_empty());
}

#[test]
fn chromium_bookmarks_keep_their_folders() {
    let (lines, left_out) = bookmarks(&named(BrowserKind::Chrome, "chrome", "Home"));
    assert_eq!(
        lines,
        [
            "Bar",
            "1 Trains: https://trains.example/ with icon",
            "1 Food/",
            "2 Bread: https://bakery.example/bread",
            "2 Empty/",
            "Other",
            "1 Sky: https://sky.example/",
            "Mobile",
        ]
    );
    assert_eq!(left_out, 1);
    let work = named(BrowserKind::Chrome, "chrome", "Work");
    assert!(bookmarks(&work).0.is_empty() && history(&work).is_empty());
}

#[test]
fn firefox_bookmarks_come_without_tags_and_searches() {
    let (lines, left_out) = bookmarks(&named(BrowserKind::Firefox, "firefox", "Home"));
    assert_eq!(
        lines,
        [
            "Menu",
            "1 Travel/",
            "2 Ferry again: https://ferry.example/",
            "Bar",
            "1 Trains: https://trains.example/ with icon",
            "1 Ferry: https://ferry.example/",
            "Other",
        ]
    );
    assert_eq!(left_out, 1);
}

#[test]
fn the_history_has_what_the_user_saw_in_this_time() {
    let chrome = history(&named(BrowserKind::Chrome, "chrome", "Home"));
    let expected = [
        page(
            "https://trains.example/",
            "Night trains",
            &[1000, 5000],
            true,
        ),
        page("https://bakery.example/bread", "Bread", &[2000], false),
    ];
    assert_eq!(chrome, expected);
    let firefox = history(&named(BrowserKind::Firefox, "firefox", "Home"));
    let expected = [
        page("https://trains.example/", "Night trains", &[1000], true),
        page("https://ferry.example/", "", &[2000], false),
    ];
    assert_eq!(firefox, expected);
}

#[test]
fn damaged_files_are_reported() {
    let folder = tempfile::tempdir().unwrap();
    let profile = folder.path().join("Default");
    fs::create_dir(&profile).unwrap();
    for file in ["Preferences", "Bookmarks", "History"] {
        fs::write(profile.join(file), "{").unwrap();
    }
    let found = profiles(BrowserKind::Edge, folder.path());
    assert_eq!(found[0].name, "Default");
    let result = found[0].bookmarks(is_website);
    assert!(matches!(result, Err(Error::Damaged)));
    let result = found[0].history(0..=NOW, is_website);
    assert!(matches!(result, Err(Error::Damaged)));
}
