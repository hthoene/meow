//! Finds other browsers and reads the bookmarks and the history of their profiles.
//!
//! Nothing here ever writes to them, also while they run. Their files can contain anything, so whatever
//! does not make sense is left out, and there is a limit for everything.

mod chromium;
mod file;
mod firefox;
mod icons;

use std::{
    cmp::Reverse,
    collections::HashMap,
    ops::{ControlFlow, RangeInclusive},
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use meow_sqlite::Database;
use meow_ui_protocol::BrowserKind;
use thiserror::Error;

use self::file::Reader;

/// More than anybody has collected by hand.
const MAX_BOOKMARKS: usize = 100_000;
/// Only the newest ones count if there are more, so that Meow stays fast.
const MAX_VISITS: usize = 300_000;

/// Why something of another browser cannot be read.
#[derive(Debug, Error)]
pub enum Error {
    #[error("the file cannot be read")]
    Unreadable(#[from] std::io::Error),
    #[error("the file is damaged or of an unknown kind")]
    Damaged,
    #[error("the file has more in it than Meow accepts")]
    TooLarge,
}

impl From<meow_sqlite::Error> for Error {
    fn from(cause: meow_sqlite::Error) -> Self {
        match cause {
            meow_sqlite::Error::Read(cause) => Self::Unreadable(cause),
            meow_sqlite::Error::Damaged => Self::Damaged,
        }
    }
}

/// Where a browser stores all of its profiles.
#[derive(Debug, Clone)]
pub struct Place {
    pub kind: BrowserKind,
    pub folder: PathBuf,
}

/// A profile of another browser.
#[expect(
    missing_debug_implementations,
    reason = "the name can be the one of a person"
)]
#[derive(Clone)]
pub struct Profile {
    pub kind: BrowserKind,
    pub name: String,
    folder: PathBuf,
}

/// The parts of the bookmarks that every browser has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// What the bookmarks bar shows.
    Bar,
    /// Only Firefox has it.
    Menu,
    Other,
    /// From a phone.
    Mobile,
}

/// A bookmark or a folder.
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct Entry {
    pub name: String,
    /// In milliseconds since 1970, if the browser knows it.
    pub added: Option<u64>,
    pub content: Content,
}

#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub enum Content {
    Folder(Vec<Entry>),
    Page {
        url: String,
        /// A `data:` address.
        icon: Option<Arc<str>>,
    },
}

#[derive(Default)]
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct Bookmarks {
    pub parts: Vec<(Part, Vec<Entry>)>,
    /// How many have an address that was not wanted.
    pub left_out: u32,
}

/// A page and when it was visited.
#[expect(
    missing_debug_implementations,
    reason = "addresses must not be printed"
)]
pub struct Page {
    pub url: String,
    pub title: String,
    pub icon: Option<Arc<str>>,
    /// In milliseconds since 1970.
    pub visits: Vec<u64>,
}

/// Decides by the address what is read.
pub type Filter = fn(&str) -> bool;

/// All profiles in these places, those of the same browser together. The one that was used last comes
/// first.
pub fn find(places: &[Place]) -> Vec<Profile> {
    let mut kinds: Vec<_> = places.iter().map(|place| place.kind).collect();
    kinds.dedup();
    let of_kind = |kind| {
        let places = places.iter().filter(move |place| place.kind == kind);
        let profiles = places.flat_map(|place| match kind {
            BrowserKind::Firefox => firefox::profiles(&place.folder),
            _ => chromium::profiles(&place.folder),
        });
        let mut profiles: Vec<_> = profiles
            .map(|(name, folder)| Profile { kind, name, folder })
            .collect();
        profiles.sort_by_key(|profile| Reverse(profile.used()));
        profiles
    };
    kinds.into_iter().flat_map(of_kind).collect()
}

impl Profile {
    fn used(&self) -> Option<SystemTime> {
        let history = match self.kind {
            BrowserKind::Firefox => firefox::DATABASE,
            _ => chromium::HISTORY,
        };
        let details = self.folder.join(history).metadata();
        details.and_then(|details| details.modified()).ok()
    }

    /// Reads the bookmarks with addresses that `keeps` wants.
    pub fn bookmarks(&self, keeps: Filter) -> Result<Bookmarks, Error> {
        let mut bookmarks = match self.kind {
            BrowserKind::Firefox => firefox::bookmarks(&self.folder, keeps),
            _ => chromium::bookmarks(&self.folder, keeps),
        }?;
        let mut pages = Vec::new();
        for (_, entries) in &mut bookmarks.parts {
            collect_pages(entries, &mut pages);
        }
        if pages.len() > MAX_BOOKMARKS {
            return Err(Error::TooLarge);
        }
        self.add_icons(pages.into_iter());
        Ok(bookmarks)
    }

    /// Reads the pages that were visited in this time, in milliseconds since 1970.
    pub fn history(&self, time: RangeInclusive<u64>, keeps: Filter) -> Result<Vec<Page>, Error> {
        let mut pages = match self.kind {
            BrowserKind::Firefox => firefox::history(&self.folder, &time, keeps),
            _ => chromium::history(&self.folder, &time, keeps),
        }?;
        self.add_icons(pages.iter_mut().map(|page| (&*page.url, &mut page.icon)));
        Ok(pages)
    }

    fn add_icons<'a>(&self, pages: impl Iterator<Item = (&'a str, &'a mut Option<Arc<str>>)>) {
        icons::add(&self.folder, self.kind == BrowserKind::Firefox, pages);
    }
}

fn collect_pages<'a>(
    entries: &'a mut [Entry],
    pages: &mut Vec<(&'a str, &'a mut Option<Arc<str>>)>,
) {
    for entry in entries {
        match &mut entry.content {
            Content::Folder(entries) => collect_pages(entries, pages),
            Content::Page { url, icon } => pages.push((url, icon)),
        }
    }
}

/// The pages of these visits, which are pairs of the number of the page and the time.
fn visited_pages(
    database: &Database<Reader>,
    table: &str,
    mut visits: Vec<(i64, u64)>,
    keeps: Filter,
) -> Result<Vec<Page>, Error> {
    if visits.len() > MAX_VISITS {
        visits.sort_unstable_by_key(|(_, at)| Reverse(*at));
        visits.truncate(MAX_VISITS);
    }
    let mut times: HashMap<i64, Vec<u64>> = HashMap::new();
    for (page, at) in visits {
        times.entry(page).or_default().push(at);
    }
    let mut pages = Vec::new();
    let columns = ["id", "url", "title", "hidden"];
    database.read(table, columns, |[id, url, title, hidden]| {
        if let Some(url) = url.text().filter(|url| keeps(url))
            && hidden.number() != Some(1)
            && let Some(visits) = id.number().and_then(|id| times.remove(&id))
        {
            pages.push(Page {
                url: url.to_owned(),
                title: title.text().unwrap_or_default().to_owned(),
                icon: None,
                visits,
            });
        }
        ControlFlow::Continue(())
    })?;
    Ok(pages)
}

/// Whether a browser really keeps a profile in this folder.
fn has(folder: &Path, file: &str) -> bool {
    folder.join(file).is_file()
}

#[cfg(test)]
mod tests;
