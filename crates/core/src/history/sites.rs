//! Which websites someone uses, and what the address bar completes with them.

use std::{
    collections::{BTreeMap, HashMap},
    ops::Bound,
};

use super::{
    KnownPage,
    file::Record,
    pages::{Page, Pages},
    ranks::{hours, weight},
};
use crate::{
    completion::{Completion, Typed, start_page, website_name},
    query::bare,
};

/// Visits with less time between them are one occasion, however many pages the user looks at.
const PAUSE_MILLISECONDS: u64 = 30 * 60 * 1000;
/// A website that was only read once must not take the place of a search for the same word.
const ENOUGH_OCCASIONS: u32 = 2;
/// Stands for pages that count for no website.
const NONE: u32 = u32::MAX;

#[derive(Default)]
pub(super) struct Sites {
    /// Positions in `all`, by the name of the website.
    names: BTreeMap<Box<str>, u32>,
    all: Vec<Site>,
    /// The website of each page, as a position in `all`.
    of_page: Vec<u32>,
    /// The user removed these from the suggestions. Only what is later than this time counts.
    ignored: HashMap<Box<str>, u64>,
}

#[derive(Default)]
struct Site {
    ignored_until: u64,
    last_visit: u64,
    /// The page of the last visit.
    last_page: usize,
    occasions: u32,
    is_typed: bool,
}

impl Site {
    fn is_used(&self) -> bool {
        self.is_typed || self.occasions >= ENOUGH_OCCASIONS
    }
}

impl Sites {
    /// `address` is none if the page counts for no website.
    fn add_page(&mut self, address: Option<&str>) {
        let name = address.and_then(website_name).map(str::to_lowercase);
        let site = name.map_or(NONE, |name| {
            if let Some(known) = self.names.get(&*name) {
                return *known;
            }
            let position = u32::try_from(self.all.len()).unwrap_or(NONE);
            self.all.push(Site {
                ignored_until: self.ignored.get(&*name).copied().unwrap_or_default(),
                ..Site::default()
            });
            self.names.insert(name.into(), position);
            position
        });
        self.of_page.push(site);
    }

    /// The visits of a website have to come in their order.
    fn visit(&mut self, page: usize, at: u64, typed: Option<u64>) {
        let site = self.of_page.get(page).copied().unwrap_or(NONE);
        let site = usize::try_from(site)
            .ok()
            .and_then(|site| self.all.get_mut(site));
        let Some(site) = site else { return };
        if at > site.ignored_until {
            let is_new = site.occasions == 0 || at >= site.last_visit + PAUSE_MILLISECONDS;
            site.occasions += u32::from(is_new);
            site.is_typed |= typed.is_some_and(|typed| typed > site.ignored_until);
        }
        if at >= site.last_visit {
            (site.last_visit, site.last_page) = (at, page);
        }
    }

    fn get(&self, name: &str) -> Option<(u32, &Site)> {
        let position = *self.names.get(&*name.to_lowercase())?;
        Some((position, self.all.get(usize::try_from(position).ok()?)?))
    }

    fn beginning_with(&self, start: &str) -> impl Iterator<Item = (&str, &Site)> {
        let range = (Bound::Included(start), Bound::Unbounded);
        let names = self.names.range::<str, _>(range);
        let names = names.take_while(move |(name, _)| name.starts_with(start));
        names.filter_map(|(name, position)| {
            Some((&**name, self.all.get(usize::try_from(*position).ok()?)?))
        })
    }

    pub(super) fn ignore(&mut self, name: &str, until: u64) {
        self.ignored.insert(name.into(), until);
    }

    pub(super) fn ignored_count(&self) -> usize {
        self.ignored.len()
    }

    pub(super) fn write(&self, text: &mut Vec<u8>) {
        for (name, until) in &self.ignored {
            Record::ignored(name, *until).write(text);
        }
    }
}

impl Pages {
    /// Counts everything again.
    pub(super) fn count_sites(&mut self) {
        let mut sites = Sites {
            ignored: std::mem::take(&mut self.sites.ignored),
            ..Sites::default()
        };
        for page in self.pages() {
            sites.add_page(self.address_for_site(page));
        }
        for (page, at) in self.visits() {
            sites.visit(page, at, self.at(page).and_then(|page| page.typed));
        }
        // Nothing may be left of a website whose visits are gone.
        let names = &sites.names;
        sites.ignored.retain(|name, _| names.contains_key(name));
        self.sites = sites;
    }

    /// Counts the visits that have just been added to the end.
    pub(super) fn count_new_visits(&mut self, address: &str, visits: &[u64]) {
        let Some(position) = self.position(address) else {
            return;
        };
        let Some(page) = self.at(position) else {
            return;
        };
        let typed = page.typed;
        if position >= self.sites.of_page.len() {
            let address = self.address_for_site(page).map(str::to_owned);
            self.sites.add_page(address.as_deref());
        }
        for at in visits {
            self.sites.visit(position, *at, typed);
        }
    }

    /// Someone who searches does not use the website of the search engine.
    fn address_for_site<'a>(&self, page: &'a Page) -> Option<&'a str> {
        (!self.has_results(page)).then_some(&*page.address)
    }

    /// The user does not want to see the start page of a website any more, so all visits until now do not count.
    pub(super) fn ignore_site(&mut self, address: &str) {
        let Some(name) = website_name(address).map(str::to_lowercase) else {
            return;
        };
        if bare(address).len() > name.len() {
            return;
        }
        if let Some((_, site)) = self.sites.get(&name) {
            let until = site.last_visit;
            self.sites.ignore(&name, until);
            self.count_sites();
        }
    }

    /// The website that the user most likely begins to type, or one of its pages if they typed more than its
    /// name. `bookmarks` are the addresses of those that begin like this.
    pub(super) fn complete(
        &self,
        typed: &Typed,
        bookmarks: &[String],
        now: u64,
    ) -> Option<Completion<KnownPage>> {
        let (address, missing) = match typed.website() {
            Some(name) => self.complete_page(typed, name, bookmarks, now),
            None => self.complete_name(typed, bookmarks, now),
        }?;
        let known = self.get(&address);
        // The start page may only lead to others.
        let like = known.or_else(|| {
            let (_, site) = self.sites.get(website_name(&address)?)?;
            self.at(site.last_page)
        });
        Some(Completion {
            text: typed.completed(&missing),
            page: KnownPage {
                title: known.map_or_default(|page| page.title.to_string()),
                icon: like.and_then(|page| self.icon_of(page).cloned()),
                address,
            },
        })
    }

    /// The address of the start page, and what is missing of the name.
    fn complete_name(
        &self,
        typed: &Typed,
        bookmarks: &[String],
        now: u64,
    ) -> Option<(String, String)> {
        let start = typed.rest().to_lowercase();
        let bookmarks = bookmarks.iter();
        let bookmarks: Vec<_> = bookmarks
            .filter_map(|address| Some((website_name(address)?.to_lowercase(), address)))
            .collect();
        let is_bookmark = |name: &str| bookmarks.iter().any(|(known, _)| known == name);
        // Nothing is missing.
        if self.sites.get(&start).is_some() || is_bookmark(&start) {
            return None;
        }
        let visited = self.sites.beginning_with(&start);
        let visited = visited.filter(|(name, site)| site.is_used() || is_bookmark(name));
        let visited = visited.filter_map(|(name, site)| {
            let weight = weight(hours(site.last_visit), hours(now));
            let address = &*self.at(site.last_page)?.address;
            Some((
                weight.saturating_mul(site.occasions),
                site.last_visit,
                name,
                address,
            ))
        });
        let unvisited = bookmarks.iter();
        let unvisited = unvisited.map(|(name, address)| (0, 0, &**name, address.as_str()));
        let possible = visited.chain(unvisited);
        let possible = possible.filter(|(.., address)| typed.has_scheme_of(address));
        let (.., name, address) = possible.max_by_key(|(score, last, ..)| (*score, *last))?;
        Some((start_page(address), name.get(start.len()..)?.to_owned()))
    }

    /// The address of a page of this website, and what is missing of it.
    fn complete_page(
        &self,
        typed: &Typed,
        name: &str,
        bookmarks: &[String],
        now: u64,
    ) -> Option<(String, String)> {
        // Whoever only ends the name wants the start page.
        if typed.rest().len() <= name.len() + 1 {
            return None;
        }
        let site = self.sites.get(name).map(|(position, _)| position);
        let pages = self.sites.of_page.iter().enumerate();
        let pages = pages.filter(|(_, of_page)| Some(**of_page) == site);
        let visited = pages.filter_map(|(position, _)| {
            let page = self.at(position)?;
            let missing = typed.missing(&page.address)?;
            let place = self.ranks().get(position)?.place(hours(now));
            Some((place, &*page.address, missing))
        });
        let bookmarks = bookmarks.iter();
        let bookmarks =
            bookmarks.filter_map(|address| Some(((0, 0), &**address, typed.missing(address)?)));
        let possible: Vec<_> = visited.chain(bookmarks).collect();
        if possible.iter().any(|(.., missing)| missing.is_empty()) {
            return None;
        }
        let best = possible.into_iter().max_by_key(|(place, ..)| *place);
        best.map(|(_, address, missing)| (address.to_owned(), missing.to_owned()))
    }
}
