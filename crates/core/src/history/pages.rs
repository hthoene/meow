//! The history in memory.

use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::Arc,
};

use super::{
    Forgotten,
    file::{Record, icon_number, lines},
    ranks::Rank,
    searches::{self, Searches},
    sites::Sites,
};
use crate::query::{bare, searched_text};

/// All visits in their order, and what is known about their pages.
#[derive(Default)]
pub(super) struct Pages {
    all: Vec<Page>,
    /// The one of each page.
    ranks: Vec<Rank>,
    /// Positions in `all`.
    known: HashMap<Arc<str>, usize>,
    visits: Vec<Visit>,
    icons: HashMap<u64, Arc<str>>,
    pub(super) searches: Searches,
    /// The pages with results, and the [`key`](searches::key) of their search.
    results: HashMap<Arc<str>, Box<str>>,
    pub(super) sites: Sites,
}

pub(super) struct Page {
    pub(super) address: Arc<str>,
    pub(super) title: Box<str>,
    icon: Option<u64>,
    /// When the user last typed its address.
    pub(super) typed: Option<u64>,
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
        let text = searched_text(&title, &address).into();
        Self {
            address,
            title,
            icon,
            typed: None,
            text,
        }
    }

    pub(super) fn text(&self) -> &str {
        &self.text
    }
}

impl Pages {
    /// Reads the content of the file, and what is not in it yet.
    pub(super) fn read<'a>(parts: impl Iterator<Item = &'a [u8]>) -> (Self, usize) {
        let mut pages = Self::default();
        let mut line_count = 0;
        for record in parts.flat_map(lines) {
            line_count += 1;
            if let Some(record) = record {
                pages.add(&record);
            }
        }
        pages.sort_visits();
        pages.count_sites();
        (pages, line_count)
    }

    /// Applies something new, which is what a line of the file contains.
    pub(super) fn apply(&mut self, record: &Record<'_>) {
        self.add(record);
        self.sort_visits();
        self.count_new_visits(&record.url, &record.visits);
    }

    pub(super) fn apply_all(&mut self, records: &[Record<'_>]) {
        for record in records {
            self.add(record);
        }
        self.sort_visits();
        self.count_sites();
    }

    /// The addresses and times of all visits.
    pub(super) fn known_visits(&self) -> HashSet<(&str, u64)> {
        let visits = self.visits.iter();
        let known =
            visits.filter_map(|visit| Some((&*self.all.get(visit.page)?.address, visit.at)));
        known.collect()
    }

    /// The clock may have been changed, and a file that was written again is in the order of the pages.
    fn sort_visits(&mut self) {
        // This is quick if nearly everything has its place.
        self.visits.sort_by_key(|visit| visit.at);
    }

    fn add(&mut self, record: &Record<'_>) {
        if let Some(image) = &record.image {
            let number = record.icon.unwrap_or_else(|| icon_number(image));
            self.icons.insert(number, Arc::from(image.as_ref()));
            return;
        }
        if record.url.is_empty() {
            if let Some(terms) = &record.search {
                self.searches.add(terms, &record.visits);
            }
            if let (Some(website), Some(until)) = (&record.ignored, record.visits.first()) {
                self.sites.ignore(website, *until);
            }
            return;
        }
        let known = self.known.get(record.url.as_ref()).copied();
        // Whatever is still learned about a page after it was removed must not bring it back.
        if known.is_none() && record.visits.is_empty() {
            return;
        }
        let page = known.unwrap_or_else(|| self.add_page(record));
        if let (Some(known), Some(rank)) = (self.all.get_mut(page), self.ranks.get_mut(page)) {
            if let Some(title) = &record.title
                && **title != *known.title
            {
                known.title = title.as_ref().into();
                known.text = searched_text(title, &known.address).into();
                rank.describe(&known.text);
            }
            known.icon = record.icon.or(known.icon);
            known.typed = record.typed.or(known.typed);
            for at in &record.visits {
                rank.visit(*at);
            }
            if let Some(terms) = &record.search {
                let address = Arc::clone(&known.address);
                self.results.insert(address, searches::key(terms));
            }
        }
        let visits = record.visits.iter().map(|at| Visit { at: *at, page });
        self.visits.extend(visits);
    }

    fn add_page(&mut self, record: &Record<'_>) -> usize {
        let address: Arc<str> = Arc::from(record.url.as_ref());
        let title = record.title.as_deref().unwrap_or_default();
        let position = self.all.len();
        self.known.insert(Arc::clone(&address), position);
        let page = Page::new(address, title.into(), None);
        let mut rank = Rank::default();
        rank.describe(&page.text);
        self.ranks.push(rank);
        self.all.push(page);
        position
    }

    pub(super) fn has_icon(&self, number: u64) -> bool {
        self.icons.contains_key(&number)
    }

    pub(super) fn icon_of(&self, page: &Page) -> Option<&Arc<str>> {
        self.icons.get(&page.icon?)
    }

    pub(super) fn at(&self, position: usize) -> Option<&Page> {
        self.all.get(position)
    }

    /// Whether the page only has the results of a search that is known itself.
    pub(super) fn is_known_search(&self, page: &Page) -> bool {
        let search = self.results.get(&page.address);
        search.is_some_and(|search| self.searches.contains(search))
    }

    pub(super) fn has_results(&self, page: &Page) -> bool {
        self.results.contains_key(&page.address)
    }

    pub(super) fn pages(&self) -> &[Page] {
        &self.all
    }

    /// The positions of the pages and the times, the first one first.
    pub(super) fn visits(&self) -> impl Iterator<Item = (usize, u64)> {
        self.visits.iter().map(|visit| (visit.page, visit.at))
    }

    pub(super) fn position(&self, address: &str) -> Option<usize> {
        self.known.get(address).copied()
    }

    pub(super) fn ranks(&self) -> &[Rank] {
        &self.ranks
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

    /// Forgets the visits of all pages, or of one, except for those at the end of the time, and the
    /// searches that belong to them. Returns whether there was something to forget.
    pub(super) fn remove(&mut self, address: Option<&str>, since: u64, until: u64) -> bool {
        let page = match address.map(|address| self.known.get(address)) {
            Some(None) => return false,
            page => page.flatten().copied(),
        };
        let is_changed = match address {
            Some(address) => {
                let search = self.results.get(address);
                search.is_some_and(|search| self.searches.forget(search))
            }
            None => self.searches.forget_time(since, until),
        };
        let visits = self.take_visits(|visit| {
            let is_meant = page.is_none_or(|page| page == visit.page);
            is_meant && (since..until).contains(&visit.at)
        });
        is_changed || !visits.is_empty()
    }

    /// Forgets a suggestion and returns the visits that are gone with it.
    pub(super) fn forget(&mut self, suggestion: &Forgotten) -> Vec<(Arc<str>, u64)> {
        let pages = self.all.iter().enumerate();
        let meant: HashSet<_> = match suggestion {
            Forgotten::Page(address) => pages
                .filter(|(_, page)| bare(&page.address) == bare(address))
                .map(|(position, _)| position)
                .collect(),
            Forgotten::Search(terms) => {
                let key = searches::key(terms);
                self.searches.forget(&key);
                let results = self.results.iter().filter(|(_, search)| **search == key);
                results
                    .filter_map(|(address, _)| self.known.get(address).copied())
                    .collect()
            }
        };
        let visits = self.take_visits(|visit| meant.contains(&visit.page));
        if let Forgotten::Page(address) = suggestion {
            self.ignore_site(address);
        }
        visits
    }

    fn take_visits(&mut self, is_meant: impl Fn(&Visit) -> bool) -> Vec<(Arc<str>, u64)> {
        let taken = self.visits.extract_if(.., |visit| is_meant(visit));
        let taken = taken.filter_map(|visit| {
            let page = self.all.get(visit.page)?;
            Some((Arc::clone(&page.address), visit.at))
        });
        let taken: Vec<_> = taken.collect();
        if !taken.is_empty() {
            self.forget_unvisited();
        }
        taken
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
        position = 0;
        self.ranks.retain_mut(|rank| {
            position += 1;
            rank.forget_visits();
            place_of(position - 1).is_some()
        });
        self.known.retain(|_, position| {
            let place = place_of(*position);
            *position = place.unwrap_or_default();
            place.is_some()
        });
        self.results
            .retain(|address, _| self.known.contains_key(address));
        for visit in &mut self.visits {
            visit.page = place_of(visit.page).unwrap_or_default();
            if let Some(rank) = self.ranks.get_mut(visit.page) {
                rank.visit(visit.at);
            }
        }
        let used: HashSet<_> = self.all.iter().filter_map(|page| page.icon).collect();
        self.icons.retain(|number, _| used.contains(number));
        self.count_sites();
    }

    /// How many lines [`Pages::write`] needs.
    pub(super) fn line_count(&self) -> usize {
        self.all.len() + self.icons.len() + self.searches.len() + self.sites.ignored_count()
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
                typed: page.typed,
                ignored: None,
                search: self
                    .results
                    .get(&page.address)
                    .map(|key| Cow::Borrowed(&**key)),
            };
            record.write(&mut text);
        }
        self.searches.write(&mut text);
        self.sites.write(&mut text);
        text
    }
}
