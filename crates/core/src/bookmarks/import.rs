//! Adds the bookmarks of another browser.

use std::collections::{HashMap, HashSet};

use meow_module_api::tabs::Timestamp;
use meow_other_browsers::{Content, Entry};
use meow_ui_protocol::BookmarkId;

use super::{Bookmarks, Page, shorten};

/// How many bookmarks are new, and how many Meow already had.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub(crate) added: u32,
    pub(crate) kept: u32,
}

/// The existing folders by their place and name.
type Folders = HashMap<(Option<BookmarkId>, String), BookmarkId>;

impl Bookmarks {
    /// Adds what is new in a folder with this name, or on the top level. A page that is a bookmark
    /// already stays where the user has it, and folders that would be empty do not appear.
    pub(crate) fn import(
        &mut self,
        parts: Vec<(Option<&str>, Vec<Entry>)>,
        now: Timestamp,
    ) -> Counts {
        let pages = self.entries.iter().filter_map(|entry| entry.page.as_ref());
        let known: HashSet<_> = pages.map(|page| &*page.url).collect();
        let mut counts = Counts::default();
        let mut new = Vec::new();
        for (name, entries) in parts {
            new.push((name, only_new(entries, &known, &mut counts)));
        }
        let folders = self.entries.iter().filter(|entry| entry.page.is_none());
        let mut folders = folders
            .map(|folder| ((folder.folder, folder.name.clone()), folder.id))
            .collect();
        for (name, entries) in new {
            if entries.is_empty() {
                continue;
            }
            let place = name.map(|name| self.folder(&mut folders, None, name, now));
            self.add_entries(&mut folders, place, entries, now);
        }
        counts
    }

    fn add_entries(
        &mut self,
        folders: &mut Folders,
        place: Option<BookmarkId>,
        entries: Vec<Entry>,
        now: Timestamp,
    ) {
        for entry in entries {
            let added = entry.added.map_or(now, Timestamp);
            match entry.content {
                Content::Folder(entries) => {
                    let folder = self.folder(folders, place, &entry.name, added);
                    self.add_entries(folders, Some(folder), entries, now);
                }
                Content::Page { url, icon } => {
                    let page = Some(Page { url, icon });
                    let entry = self.create(&entry.name, added, place, page);
                    self.entries.push(entry);
                }
            }
        }
    }

    /// The folder with this name, which may have to be created.
    fn folder(
        &mut self,
        folders: &mut Folders,
        place: Option<BookmarkId>,
        name: &str,
        added: Timestamp,
    ) -> BookmarkId {
        let key = (place, shorten(name));
        if let Some(known) = folders.get(&key) {
            return *known;
        }
        let folder = self.create(name, added, place, None);
        let id = folder.id;
        self.entries.push(folder);
        folders.insert(key, id);
        id
    }
}

/// Leaves out the pages that are known, and folders without anything new.
fn only_new(entries: Vec<Entry>, known: &HashSet<&str>, counts: &mut Counts) -> Vec<Entry> {
    let mut new = Vec::new();
    for mut entry in entries {
        match entry.content {
            Content::Folder(entries) => {
                let entries = only_new(entries, known, counts);
                if entries.is_empty() {
                    continue;
                }
                entry.content = Content::Folder(entries);
            }
            Content::Page { ref url, .. } if known.contains(&**url) => {
                counts.kept += 1;
                continue;
            }
            Content::Page { .. } => counts.added += 1,
        }
        new.push(entry);
    }
    new
}
