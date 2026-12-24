//! Chrome, Edge and other browsers that are made of Chromium.

use std::{
    collections::BTreeMap,
    ops::{ControlFlow, RangeInclusive},
    path::{Component, Path, PathBuf},
};

use serde::Deserialize;

use crate::{
    Bookmarks, Content, Entry, Error, Filter, Page, Part,
    file::{read, with_database},
    has, visited_pages,
};

pub(crate) const HISTORY: &str = "History";
/// The second file has the bookmarks of the account, if the user signed in to the browser.
const BOOKMARKS: [&str; 2] = ["Bookmarks", "AccountBookmarks"];
const PREFERENCES: &str = "Preferences";
const FIRST_PROFILE: &str = "Default";

/// Chromium counts microseconds since 1601.
const MILLISECONDS_BEFORE_1970: u64 = 11_644_473_600_000;

/// What the lowest byte of a transition says about pages that the user never saw as such: frames, and
/// addresses that a search engine was asked for.
const HIDDEN_KINDS: [i64; 3] = [3, 4, 10];
/// The other addresses of a visit only redirected to the next one.
const END_OF_REDIRECTS: i64 = 0x2000_0000;

/// The file `Local State`.
#[derive(Default, Deserialize)]
#[serde(default)]
struct LocalState {
    profile: KnownProfiles,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KnownProfiles {
    info_cache: BTreeMap<String, KnownProfile>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct KnownProfile {
    name: String,
}

#[derive(Deserialize)]
struct BookmarkFile {
    roots: Roots,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Roots {
    bookmark_bar: Node,
    other: Node,
    synced: Node,
}

/// `serde_json` stops at a depth that nobody reaches with folders.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Node {
    name: String,
    /// Missing for folders.
    url: Option<String>,
    date_added: String,
    children: Vec<Self>,
}

/// The names and folders of the profiles.
pub(crate) fn profiles(folder: &Path) -> Vec<(String, PathBuf)> {
    let state = read(&folder.join("Local State")).ok().flatten();
    let state = state.and_then(|state| serde_json::from_slice(&state).ok());
    let LocalState { profile } = state.unwrap_or_default();
    let mut known = profile.info_cache;
    known.entry(FIRST_PROFILE.to_owned()).or_default();
    let known = known.into_iter().filter(|(id, _)| is_name(id));
    let known = known.map(|(id, KnownProfile { name })| {
        let path = folder.join(&id);
        (if name.is_empty() { id } else { name }, path)
    });
    known.filter(|(_, path)| has(path, PREFERENCES)).collect()
}

/// Whether this is a folder right here.
fn is_name(folder: &str) -> bool {
    let mut parts = Path::new(folder).components();
    matches!(parts.next(), Some(Component::Normal(_))) && parts.next().is_none()
}

pub(crate) fn bookmarks(folder: &Path, keeps: Filter) -> Result<Bookmarks, Error> {
    let mut bookmarks = Bookmarks::default();
    for file in BOOKMARKS {
        let Some(content) = read(&folder.join(file))? else {
            continue;
        };
        let file = serde_json::from_slice::<BookmarkFile>(&content);
        let roots = file.map_err(|_| Error::Damaged)?.roots;
        for (part, root) in [
            (Part::Bar, roots.bookmark_bar),
            (Part::Other, roots.other),
            (Part::Mobile, roots.synced),
        ] {
            let entries = entries(root.children, keeps, &mut bookmarks.left_out);
            bookmarks.parts.push((part, entries));
        }
    }
    Ok(bookmarks)
}

fn entries(nodes: Vec<Node>, keeps: Filter, left_out: &mut u32) -> Vec<Entry> {
    let mut found = Vec::new();
    for node in nodes {
        let content = match node.url {
            Some(url) if keeps(&url) => Content::Page { url, icon: None },
            Some(_) => {
                *left_out += 1;
                continue;
            }
            None => Content::Folder(entries(node.children, keeps, left_out)),
        };
        found.push(Entry {
            name: node.name,
            added: node.date_added.parse().ok().and_then(milliseconds),
            content,
        });
    }
    found
}

fn milliseconds(time: u64) -> Option<u64> {
    (time / 1000).checked_sub(MILLISECONDS_BEFORE_1970)
}

pub(crate) fn history(
    folder: &Path,
    time: &RangeInclusive<u64>,
    keeps: Filter,
) -> Result<Vec<Page>, Error> {
    let pages = with_database(&folder.join(HISTORY), |database| {
        let mut visits = Vec::new();
        database.read(
            "visits",
            ["url", "visit_time", "transition"],
            |[page, at, transition]| {
                let at = at.number().and_then(|at| milliseconds(at.try_into().ok()?));
                let transition = transition.number().unwrap_or_default();
                let is_seen = transition & END_OF_REDIRECTS != 0
                    && !HIDDEN_KINDS.contains(&(transition & 0xff));
                if let (Some(page), Some(at), true) = (page.number(), at, is_seen)
                    && time.contains(&at)
                {
                    visits.push((page, at));
                }
                ControlFlow::Continue(())
            },
        )?;
        visited_pages(database, "urls", visits, keeps)
    })?;
    Ok(pages.unwrap_or_default())
}
