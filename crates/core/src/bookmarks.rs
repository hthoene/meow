//! The bookmarks of a profile and their folders.

mod file;
mod import;
#[cfg(test)]
mod tests;

use std::{cell::OnceCell, collections::HashSet, mem::take, sync::Arc};

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{
    Bookmark, BookmarkBar, BookmarkContent, BookmarkId, BookmarkList, BookmarkName, PageAddress,
};

use self::file::{BookmarkFile, Loaded};
use crate::{
    icon_table::IconTable,
    query::{Query, searched_text},
    stored_file::StoredFile,
    writer::Writer,
};

/// Some pages put whole texts into their title.
const MAX_NAME_CHARACTERS: usize = 1000;

/// What a profile saved. Nothing is written before the first change.
#[derive(Default)]
pub(crate) struct Bookmarks {
    /// In any order, except that those of the same folder are in the one of the user.
    entries: Vec<Entry>,
    last_id: u32,
    /// None if nothing may be stored.
    file: Option<StoredFile>,
    writer: Option<Writer<BookmarkFile>>,
    /// What the search looks at for each entry, once it was needed. A change drops it.
    texts: OnceCell<Vec<String>>,
}

#[derive(Clone)]
struct Entry {
    id: BookmarkId,
    folder: Option<BookmarkId>,
    name: String,
    added: Timestamp,
    /// None for a folder.
    page: Option<Page>,
}

#[derive(Clone)]
struct Page {
    url: String,
    icon: Option<Arc<str>>,
}

impl Bookmarks {
    /// Reads the file.
    pub(crate) fn open(file: StoredFile) -> Self {
        let loaded = file::load(&file);
        let file = loaded.is_some().then_some(file);
        let Loaded { entries, last_id } = loaded.unwrap_or_default();
        let mut bookmarks = Self {
            entries,
            last_id,
            file,
            writer: None,
            texts: OnceCell::new(),
        };
        bookmarks.repair();
        bookmarks
    }

    pub(crate) fn contains(&self, id: BookmarkId) -> bool {
        self.get(id).is_some()
    }

    /// The address behind an entry. None for a folder.
    pub(crate) fn address(&self, id: BookmarkId) -> Option<&str> {
        let page = self.get(id)?.page.as_ref()?;
        Some(&page.url)
    }

    /// The first entry with this address.
    pub(crate) fn find(&self, url: &str) -> Option<BookmarkId> {
        let has_address = |page: &Page| page.url == url;
        let mut entries = self.entries.iter();
        let found = entries.find(|entry| entry.page.as_ref().is_some_and(has_address))?;
        Some(found.id)
    }

    /// Adds a page at the end of the top level.
    pub(crate) fn add_page(
        &mut self,
        url: String,
        name: &str,
        icon: Option<&str>,
        now: Timestamp,
    ) -> BookmarkId {
        let icon = icon.map(|icon| self.share_icon(icon));
        let page = Page { url, icon };
        let entry = self.create(name, now, None, Some(page));
        let id = entry.id;
        self.entries.push(entry);
        id
    }

    /// Creates a folder in the place of an entry and puts the entry into it.
    pub(crate) fn wrap_in_folder(&mut self, id: BookmarkId, name: &str, now: Timestamp) -> bool {
        let Some(index) = self.index_of(id) else {
            return false;
        };
        let parent = self.entries.get(index).and_then(|entry| entry.folder);
        let folder = self.create(name, now, parent, None);
        let folder_id = folder.id;
        if let Some(entry) = self.entries.get_mut(index) {
            entry.folder = Some(folder_id);
        }
        self.entries.insert(index, folder);
        true
    }

    pub(crate) fn rename(&mut self, id: BookmarkId, name: &str) -> bool {
        let name = shorten(name);
        let entry = self.entries.iter_mut().find(|entry| entry.id == id);
        let entry = entry.filter(|entry| entry.name != name);
        entry.map(|entry| entry.name = name).is_some()
    }

    /// Puts an entry into a folder or the top level, in front of `before` or at the end. A folder
    /// cannot get into itself.
    pub(crate) fn move_to(
        &mut self,
        id: BookmarkId,
        folder: Option<BookmarkId>,
        before: Option<BookmarkId>,
    ) -> bool {
        let is_possible = folder.is_none_or(|folder| {
            let target = self.get(folder);
            target.is_some_and(|target| target.page.is_none()) && !self.is_within(folder, id)
        });
        if !is_possible || before == Some(id) {
            return false;
        }
        let Some(index) = self.index_of(id) else {
            return false;
        };
        let mut entry = self.entries.remove(index);
        entry.folder = folder;
        let next = before.and_then(|before| {
            let mut entries = self.entries.iter();
            entries.position(|entry| entry.id == before && entry.folder == folder)
        });
        self.entries
            .insert(next.unwrap_or(self.entries.len()), entry);
        true
    }

    /// Removes an entry, with everything in it if it is a folder.
    pub(crate) fn remove(&mut self, id: BookmarkId) -> bool {
        let before = self.entries.len();
        let mut removed = HashSet::from([id]);
        loop {
            let known = removed.len();
            let inside = self.entries.iter().filter(|entry| {
                let folder = entry.folder.as_ref();
                folder.is_some_and(|folder| removed.contains(folder))
            });
            let inside: Vec<_> = inside.map(|entry| entry.id).collect();
            removed.extend(inside);
            if removed.len() == known {
                break;
            }
        }
        self.entries.retain(|entry| !removed.contains(&entry.id));
        self.entries.len() < before
    }

    /// The website has this icon now. Returns whether that is new for one of its bookmarks.
    pub(crate) fn update_icon(&mut self, url: &str, icon: &str) -> bool {
        let is_outdated = |page: &Page| page.url == url && page.icon.as_deref() != Some(icon);
        let mut pages = self.entries.iter().filter_map(|entry| entry.page.as_ref());
        if !pages.any(is_outdated) {
            return false;
        }
        let icon = self.share_icon(icon);
        let pages = self
            .entries
            .iter_mut()
            .filter_map(|entry| entry.page.as_mut());
        for page in pages.filter(|page| page.url == url) {
            page.icon = Some(icon.clone());
        }
        true
    }

    /// Name, address and icon of the pages for what the user types.
    pub(crate) fn suggest(
        &self,
        query: &Query,
    ) -> impl Iterator<Item = (&str, &str, Option<&str>)> {
        let texts = self.texts.get_or_init(|| {
            let texts = self.entries.iter().map(|entry| {
                let url = entry.page.as_ref().map(|page| &*page.url);
                url.map_or_default(|url| searched_text(&entry.name, url))
            });
            texts.collect()
        });
        let found = self.entries.iter().zip(texts);
        let found = found.filter(|(_, text)| query.matches(text));
        found.filter_map(|(entry, _)| {
            let page = entry.page.as_ref()?;
            Some((&*entry.name, &*page.url, page.icon.as_deref()))
        })
    }

    pub(crate) fn describe(&self) -> BookmarkList {
        describe(self.entries.iter())
    }

    /// The beginning of the top level.
    pub(crate) fn describe_bar(&self, limit: usize) -> BookmarkBar {
        let mut top = self.entries.iter().filter(|entry| entry.folder.is_none());
        BookmarkBar {
            list: describe(top.by_ref().take(limit)),
            next: top.next().map(|entry| entry.id),
        }
    }

    /// Has to follow every change. Writes everything on another thread.
    pub(crate) fn save(&mut self) {
        self.texts.take();
        let Some(file) = &self.file else { return };
        let writer = self
            .writer
            .get_or_insert_with(|| Writer::new(file.clone(), "bookmarks"));
        writer.save(BookmarkFile::new(self.entries.clone(), self.last_id));
    }

    fn get(&self, id: BookmarkId) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    fn index_of(&self, id: BookmarkId) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    /// Whether an entry is this folder or somewhere in it.
    fn is_within(&self, id: BookmarkId, folder: BookmarkId) -> bool {
        let mut current = Some(id);
        while let Some(id) = current {
            if id == folder {
                return true;
            }
            current = self.get(id).and_then(|entry| entry.folder);
        }
        false
    }

    fn create(
        &mut self,
        name: &str,
        now: Timestamp,
        folder: Option<BookmarkId>,
        page: Option<Page>,
    ) -> Entry {
        self.last_id += 1;
        Entry {
            id: BookmarkId(self.last_id),
            folder,
            name: shorten(name),
            added: now,
            page,
        }
    }

    /// Bookmarks with the same icon keep it in memory only once.
    fn share_icon(&self, icon: &str) -> Arc<str> {
        let pages = self.entries.iter().filter_map(|entry| entry.page.as_ref());
        let mut icons = pages.filter_map(|page| page.icon.as_ref());
        let known = icons.find(|known| known.as_ref() == icon);
        known.map_or_else(|| Arc::from(icon), Arc::clone)
    }

    /// Brings entries in order that lead nowhere or in a circle, whoever wrote them.
    fn repair(&mut self) {
        let mut known = HashSet::new();
        self.entries.retain(|entry| known.insert(entry.id));
        let folders = self.entries.iter().filter(|entry| entry.page.is_none());
        let parents: Vec<_> = folders.map(|entry| (entry.id, entry.folder)).collect();
        // Everything that is reachable from the top level can stay where it is.
        let mut reachable = HashSet::new();
        loop {
            let before = reachable.len();
            let next = parents
                .iter()
                .filter(|(_, parent)| parent.is_none_or(|parent| reachable.contains(&parent)));
            let next: Vec<_> = next.map(|(id, _)| *id).collect();
            reachable.extend(next);
            if reachable.len() == before {
                break;
            }
        }
        for entry in &mut self.entries {
            entry.folder = take(&mut entry.folder).filter(|folder| reachable.contains(folder));
        }
    }
}

fn shorten(name: &str) -> String {
    name.trim().chars().take(MAX_NAME_CHARACTERS).collect()
}

fn describe<'a>(entries: impl Iterator<Item = &'a Entry>) -> BookmarkList {
    let mut icons = IconTable::default();
    let entries = entries.map(|entry| Bookmark {
        id: entry.id,
        folder: entry.folder,
        name: BookmarkName(entry.name.clone()),
        content: match &entry.page {
            None => BookmarkContent::Folder,
            Some(page) => BookmarkContent::Page {
                url: PageAddress(page.url.clone()),
                icon: page
                    .icon
                    .as_ref()
                    .and_then(|icon| u32::try_from(icons.add(icon)).ok()),
            },
        },
    });
    let entries = entries.collect();
    BookmarkList {
        entries,
        icons: icons.into_icons(),
    }
}
