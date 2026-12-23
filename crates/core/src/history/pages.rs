//! The history in memory.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::Arc,
};

use super::file::{Record, icon_number};

/// All visits in their order, and what is known about their pages.
#[derive(Default)]
pub(super) struct Pages {
    all: Vec<Page>,
    /// Positions in `all`.
    known: HashMap<Arc<str>, usize>,
    visits: Vec<Visit>,
    icons: HashMap<u64, Arc<str>>,
}

pub(super) struct Page {
    pub(super) address: Arc<str>,
    pub(super) title: Box<str>,
    icon: Option<u64>,
    /// Title and address in lower case, for searches.
    text: Box<str>,
}

#[derive(Clone, Copy)]
struct Visit {
    at: u64,
    /// Position in the list of pages.
    page: usize,
}

/// A part of the visits, the last one first.
pub(super) struct Found<'a> {
    pub(super) visits: Vec<(&'a Page, u64)>,
    /// The next ones are before this time. None if there are no more.
    pub(super) next: Option<u64>,
}

impl Page {
    fn new(address: Arc<str>, title: Box<str>, icon: Option<u64>) -> Self {
        let text = searched_text(&address, &title);
        Self {
            address,
            title,
            icon,
            text,
        }
    }
}

/// Nobody looks for the scheme, which would be found everywhere.
fn searched_text(address: &str, title: &str) -> Box<str> {
    let address = address.split_once("://").map_or(address, |(_, rest)| rest);
    format!("{title}\n{address}").to_lowercase().into()
}

impl Pages {
    /// Applies a line of the file.
    pub(super) fn apply(&mut self, record: &Record<'_>) {
        if let Some(image) = &record.image {
            let number = record.icon.unwrap_or_else(|| icon_number(image));
            self.icons.insert(number, Arc::from(image.as_ref()));
            return;
        }
        let known = self.known.get(record.url.as_ref()).copied();
        // Whatever is still learned about a page after it was removed must not bring it back.
        if known.is_none() && record.visits.is_empty() {
            return;
        }
        let page = known.unwrap_or_else(|| self.add_page(&record.url));
        if let Some(known) = self.all.get_mut(page) {
            if let Some(title) = &record.title
                && **title != *known.title
            {
                known.title = title.as_ref().into();
                known.text = searched_text(&known.address, title);
            }
            known.icon = record.icon.or(known.icon);
        }
        for at in &record.visits {
            // The clock may have been changed.
            let place = match self.visits.last() {
                Some(last) if last.at > *at => self.visits.partition_point(|visit| visit.at <= *at),
                _ => self.visits.len(),
            };
            self.visits.insert(place, Visit { at: *at, page });
        }
    }

    fn add_page(&mut self, address: &str) -> usize {
        let address: Arc<str> = Arc::from(address);
        let position = self.all.len();
        self.known.insert(Arc::clone(&address), position);
        self.all.push(Page::new(address, Box::default(), None));
        position
    }

    pub(super) fn has_icon(&self, number: u64) -> bool {
        self.icons.contains_key(&number)
    }

    pub(super) fn icon_of(&self, page: &Page) -> Option<&Arc<str>> {
        self.icons.get(&page.icon?)
    }

    pub(super) fn get(&self, address: &str) -> Option<&Page> {
        self.all.get(*self.known.get(address)?)
    }

    /// The visits whose page contains all words of `text`. All of the same time come together, so there
    /// can be a few more than `limit`.
    pub(super) fn find(&self, text: &str, before: Option<u64>, limit: usize) -> Found<'_> {
        let text = text.to_lowercase();
        let words: Vec<_> = text.split_whitespace().collect();
        // Whether each page contains them, as far as that is known.
        let mut matches = vec![None; if words.is_empty() { 0 } else { self.all.len() }];
        let end = before.map_or(self.visits.len(), |before| {
            self.visits.partition_point(|visit| visit.at < before)
        });
        let mut found = Vec::new();
        for Visit { at, page: position } in self.visits.iter().take(end).rev() {
            let Some(page) = self.all.get(*position) else {
                continue;
            };
            let is_match = matches.get_mut(*position).is_none_or(|known| {
                *known.get_or_insert_with(|| words.iter().all(|word| page.text.contains(word)))
            });
            if !is_match {
                continue;
            }
            if found.len() >= limit
                && let Some((_, last)) = found.last()
                && last != at
            {
                let next = Some(*last);
                return Found {
                    visits: found,
                    next,
                };
            }
            found.push((page, *at));
        }
        Found {
            visits: found,
            next: None,
        }
    }

    /// How many different pages were visited from then on.
    pub(super) fn count(&self, since: u64) -> usize {
        let start = self.visits.partition_point(|visit| visit.at < since);
        let visits = self.visits.iter().skip(start);
        visits.map(|visit| visit.page).collect::<HashSet<_>>().len()
    }

    /// Forgets the visits of all pages, or of one, except for those at the end of the time. Returns
    /// whether there was something to forget.
    pub(super) fn remove(&mut self, address: Option<&str>, since: u64, until: u64) -> bool {
        let page = match address.map(|address| self.known.get(address)) {
            Some(None) => return false,
            page => page.flatten().copied(),
        };
        let before = self.visits.len();
        self.visits.retain(|visit| {
            let is_meant = page.is_none_or(|page| page == visit.page);
            !(is_meant && (since..until).contains(&visit.at))
        });
        let is_changed = self.visits.len() < before;
        if is_changed {
            self.forget_unvisited();
        }
        is_changed
    }

    fn forget_unvisited(&mut self) {
        let mut places: Vec<Option<usize>> = vec![None; self.all.len()];
        let mut count = 0;
        let visited: HashSet<_> = self.visits.iter().map(|visit| visit.page).collect();
        for (position, place) in places.iter_mut().enumerate() {
            if visited.contains(&position) {
                *place = Some(count);
                count += 1;
            }
        }
        let place_of = |position: usize| places.get(position).copied().flatten();
        let mut position = 0;
        self.all.retain(|_| {
            position += 1;
            place_of(position - 1).is_some()
        });
        self.known.retain(|_, position| {
            let place = place_of(*position);
            *position = place.unwrap_or_default();
            place.is_some()
        });
        for visit in &mut self.visits {
            visit.page = place_of(visit.page).unwrap_or_default();
        }
        let used: HashSet<_> = self.all.iter().filter_map(|page| page.icon).collect();
        self.icons.retain(|number, _| used.contains(number));
    }

    /// How many lines [`Pages::write`] needs.
    pub(super) fn line_count(&self) -> usize {
        self.all.len() + self.icons.len()
    }

    /// Everything as the content of a new file.
    pub(super) fn write(&self) -> Vec<u8> {
        let mut visits: Vec<Vec<u64>> = vec![Vec::new(); self.all.len()];
        for visit in &self.visits {
            if let Some(visits) = visits.get_mut(visit.page) {
                visits.push(visit.at);
            }
        }
        let mut text = Vec::new();
        for (number, image) in &self.icons {
            Record::image(*number, image).write(&mut text);
        }
        for (page, visits) in self.all.iter().zip(visits) {
            let record = Record {
                url: Cow::Borrowed(&page.address),
                title: Some(Cow::Borrowed(&page.title)),
                visits,
                icon: page.icon,
                image: None,
            };
            record.write(&mut text);
        }
        text
    }
}
