//! What the user searched for in the address bar.

use std::{borrow::Cow, cmp::Reverse, collections::HashMap};

use super::{
    file::Record,
    ranks::{hours, score},
};
use crate::query::Query;

/// More than the address bar shows, because one of them can be what the user has typed already.
const SUGGESTED: usize = 9;

/// By their terms as [`key`] changes them.
#[derive(Default)]
pub(super) struct Searches(HashMap<Box<str>, Search>);

struct Search {
    /// As the user typed them the last time.
    terms: Box<str>,
    times: Vec<u64>,
}

/// The same for all terms that lead to the same results.
pub(super) fn key(terms: &str) -> Box<str> {
    let words: Vec<_> = terms.split_whitespace().collect();
    words.join(" ").to_lowercase().into()
}

impl Searches {
    pub(super) fn add(&mut self, terms: &str, times: &[u64]) {
        let search = self.0.entry(key(terms)).or_insert_with(|| Search {
            terms: "".into(),
            times: Vec::new(),
        });
        search.terms = terms.into();
        search.times.extend(times);
    }

    pub(super) fn contains(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    /// Those for what the user has typed so far, the best one first.
    pub(super) fn suggest(&self, query: &Query, now: u64) -> Vec<String> {
        let fitting = self.0.iter().filter(|(key, _)| query.matches(key));
        let mut found: Vec<_> = fitting
            .map(|(key, search)| {
                let last = search.times.iter().max().copied().unwrap_or_default();
                let count = u32::try_from(search.times.len()).unwrap_or(u32::MAX);
                let score = score(hours(last), count, hours(now));
                (Reverse((query.begins(key), score, last)), search)
            })
            .collect();
        found.sort_by_key(|(place, _)| *place);
        let best = found.into_iter().take(SUGGESTED);
        best.map(|(_, search)| search.terms.to_string()).collect()
    }

    /// Returns whether there was something to forget, like the others.
    pub(super) fn forget(&mut self, key: &str) -> bool {
        self.0.remove(key).is_some()
    }

    pub(super) fn forget_time(&mut self, since: u64, until: u64) -> bool {
        let mut is_changed = false;
        self.0.retain(|_, search| {
            let before = search.times.len();
            search.times.retain(|at| !(since..until).contains(at));
            is_changed |= search.times.len() < before;
            !search.times.is_empty()
        });
        is_changed
    }

    pub(super) fn write(&self, text: &mut Vec<u8>) {
        for Search { terms, times } in self.0.values() {
            Record::search(terms, times.clone()).write(text);
        }
    }
}

impl<'a> Record<'a> {
    pub(super) fn search(terms: &'a str, times: Vec<u64>) -> Self {
        Self {
            search: Some(Cow::Borrowed(terms)),
            visits: times,
            ..Self::default()
        }
    }
}
