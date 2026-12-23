//! Firefox, which keeps bookmarks and history in the same database.

use std::{
    collections::{HashMap, HashSet},
    fs,
    ops::{ControlFlow, RangeInclusive},
    path::{Path, PathBuf},
};

use meow_sqlite::{Database, Value};

use crate::{
    Bookmarks, Content, Entry, Error, Filter, Page, Part,
    file::{Reader, read, with_database},
    has, visited_pages,
};

pub(crate) const DATABASE: &str = "places.sqlite";
/// The fixed names of the folders that every profile has. Next to them are the tags.
const PARTS: [(&str, Part); 4] = [
    ("toolbar_____", Part::Bar),
    ("menu________", Part::Menu),
    ("unfiled_____", Part::Other),
    ("mobile______", Part::Mobile),
];
const PAGE: i64 = 1;
const FOLDER: i64 = 2;
/// Deeper folders would only be damage.
const MAX_DEPTH: usize = 100;
/// Visits that the user never saw as pages: in frames, and files that were saved.
const HIDDEN_KINDS: [i64; 4] = [0, 4, 7, 8];

/// The names and folders of the profiles.
pub(crate) fn profiles(folder: &Path) -> Vec<(String, PathBuf)> {
    let list = read(&folder.join("profiles.ini")).ok().flatten();
    let list = list.unwrap_or_default();
    let mut profiles = listed(&String::from_utf8_lossy(&list), folder);
    // Newer versions no longer list every profile.
    for parent in [folder.to_owned(), folder.join("Profiles")] {
        let entries = fs::read_dir(parent).into_iter().flatten().flatten();
        for path in entries.map(|entry| entry.path()) {
            if profiles.iter().all(|(_, known)| *known != path) {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let name = name.split_once('.').map_or(&*name, |(_, name)| name);
                profiles.push((name.to_owned(), path));
            }
        }
    }
    profiles.retain(|(_, path)| has(path, DATABASE));
    profiles
}

/// Reads the sections of the profiles, each with a line for its name and one for its folder.
fn listed(list: &str, folder: &Path) -> Vec<(String, PathBuf)> {
    let sections = list.split("\n[").filter_map(|section| {
        let section = section.trim_start_matches('[');
        let value = |key: &str| {
            let mut lines = section.lines().filter_map(|line| line.split_once('='));
            lines.find(|(known, _)| *known == key)
        };
        if !section.starts_with("Profile") {
            return None;
        }
        let ((_, name), (_, path)) = (value("Name")?, value("Path")?);
        // An absolute path stays as it is. The parts make the same path as the one of the disk.
        let path = folder.join(path).components().collect();
        Some((name.to_owned(), path))
    });
    sections.collect()
}

struct Stored {
    id: i64,
    position: i64,
    kind: i64,
    page: Option<i64>,
    name: String,
    added: Option<u64>,
}

pub(crate) fn bookmarks(folder: &Path, keeps: Filter) -> Result<Bookmarks, Error> {
    let bookmarks = with_database(&folder.join(DATABASE), |database| {
        let mut parts = Vec::new();
        let mut children: HashMap<i64, Vec<Stored>> = HashMap::new();
        let columns = [
            "id",
            "type",
            "fk",
            "parent",
            "position",
            "title",
            "dateadded",
            "guid",
        ];
        database.read("moz_bookmarks", columns, |row| {
            let [id, kind, page, parent, position, title, added, guid] = row;
            let (Some(id), Some(kind)) = (id.number(), kind.number()) else {
                return ControlFlow::Continue(());
            };
            let mut known = PARTS.iter();
            if let Some((_, part)) = known.find(|(name, _)| guid.text() == Some(name)) {
                parts.push((id, *part));
            }
            let stored = Stored {
                id,
                position: position.number().unwrap_or(i64::MAX),
                kind,
                page: page.number(),
                name: title.text().unwrap_or_default().to_owned(),
                added: added.number().and_then(milliseconds),
            };
            let parent = parent.number().unwrap_or_default();
            children.entry(parent).or_default().push(stored);
            ControlFlow::Continue(())
        })?;
        let mut tree = Tree {
            addresses: addresses(database, &children)?,
            children,
            keeps,
            left_out: 0,
        };
        let parts = parts.into_iter();
        let parts = parts.map(|(id, part)| (part, tree.entries(id, MAX_DEPTH)));
        Ok(Bookmarks {
            parts: parts.collect(),
            left_out: tree.left_out,
        })
    })?;
    Ok(bookmarks.unwrap_or_default())
}

/// The addresses of all pages that are bookmarks.
fn addresses(
    database: &Database<Reader>,
    bookmarks: &HashMap<i64, Vec<Stored>>,
) -> Result<HashMap<i64, String>, Error> {
    let pages = bookmarks.values().flatten().filter_map(|entry| entry.page);
    let used: HashSet<_> = pages.collect();
    let mut addresses = HashMap::new();
    database.read("moz_places", ["id", "url"], |[id, url]| {
        if let (Some(id), Value::Text(url)) = (id.number(), url)
            && used.contains(&id)
        {
            addresses.insert(id, url);
        }
        ControlFlow::Continue(())
    })?;
    Ok(addresses)
}

struct Tree {
    /// By the number of their folder.
    children: HashMap<i64, Vec<Stored>>,
    addresses: HashMap<i64, String>,
    keeps: Filter,
    left_out: u32,
}

impl Tree {
    /// Takes them out, so that no folder can contain itself.
    fn entries(&mut self, folder: i64, depth: usize) -> Vec<Entry> {
        let Some(depth) = depth.checked_sub(1) else {
            return Vec::new();
        };
        let mut stored = self.children.remove(&folder).unwrap_or_default();
        stored.sort_by_key(|entry| entry.position);
        let entries = stored.into_iter().filter_map(|entry| {
            let content = match entry.kind {
                PAGE => {
                    let url = self.addresses.get(&entry.page?)?;
                    // Its own searches look like bookmarks.
                    if url.starts_with("place:") {
                        return None;
                    }
                    if !(self.keeps)(url) {
                        self.left_out += 1;
                        return None;
                    }
                    let url = url.clone();
                    Content::Page { url, icon: None }
                }
                FOLDER => Content::Folder(self.entries(entry.id, depth)),
                _ => return None,
            };
            Some(Entry {
                name: entry.name,
                added: entry.added,
                content,
            })
        });
        entries.collect()
    }
}

/// Firefox counts microseconds since 1970.
fn milliseconds(time: i64) -> Option<u64> {
    u64::try_from(time / 1000).ok()
}

pub(crate) fn history(
    folder: &Path,
    time: &RangeInclusive<u64>,
    keeps: Filter,
) -> Result<Vec<Page>, Error> {
    let pages = with_database(&folder.join(DATABASE), |database| {
        let mut visits = Vec::new();
        database.read(
            "moz_historyvisits",
            ["place_id", "visit_date", "visit_type"],
            |[page, at, kind]| {
                let at = at.number().and_then(milliseconds);
                let is_seen = !HIDDEN_KINDS.contains(&kind.number().unwrap_or_default());
                if let (Some(page), Some(at), true) = (page.number(), at, is_seen)
                    && time.contains(&at)
                {
                    visits.push((page, at));
                }
                ControlFlow::Continue(())
            },
        )?;
        visited_pages(database, "moz_places", visits, keeps)
    })?;
    Ok(pages.unwrap_or_default())
}
