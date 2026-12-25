//! Which of the visited pages someone most likely means.

use std::{cmp::Reverse, collections::BinaryHeap};

use super::pages::{Page, Pages};
use crate::query::{Outline, Query};

const MILLISECONDS_PER_HOUR: u64 = 60 * 60 * 1000;
/// More visits say nothing new.
const MAX_COUNTED_VISITS: u32 = 30;
/// Among this many pages, those come first whose website the user began to type.
const CONSIDERED: usize = 32;
/// After this many pages, the rest is read in the order of the memory, which is much faster.
const READ_BY_RANK: usize = 1000;
/// More than the address bar shows, because some of them are also open or bookmarks.
const SUGGESTED: usize = 14;

/// The score, the last visit and the position of a page.
type Place = (u32, u32, usize);

/// What decides about a page without a look at its text. These lie side by side in memory, so even all
/// pages of a large history are compared faster than one letter follows the other.
#[derive(Clone, Copy, Default)]
pub(super) struct Rank {
    outline: Outline,
    /// In hours since 1970.
    last_visit: u32,
    visit_count: u32,
}

impl Rank {
    pub(super) fn describe(&mut self, text: &str) {
        self.outline = Outline::of(text);
    }

    pub(super) fn visit(&mut self, at: u64) {
        self.last_visit = self.last_visit.max(hours(at));
        self.visit_count += 1;
    }

    pub(super) fn forget_visits(&mut self) {
        (self.last_visit, self.visit_count) = (0, 0);
    }

    fn score(&self, now: u32) -> u32 {
        score(self.last_visit, self.visit_count, now)
    }

    /// The higher one comes first.
    pub(super) fn place(&self, now: u32) -> (u32, u32) {
        (self.score(now), self.last_visit)
    }
}

/// Prefers what is used often and was used lately. The times are in hours since 1970.
pub(super) fn score(last: u32, count: u32, now: u32) -> u32 {
    weight(last, now) * count.min(MAX_COUNTED_VISITS)
}

pub(super) fn weight(last: u32, now: u32) -> u32 {
    match now.saturating_sub(last) / 24 {
        0 => 100,
        1..=6 => 70,
        7..=29 => 40,
        _ => 20,
    }
}

pub(super) fn hours(milliseconds: u64) -> u32 {
    u32::try_from(milliseconds / MILLISECONDS_PER_HOUR).unwrap_or(u32::MAX)
}

impl Pages {
    /// The pages for what the user has typed so far, the best one first.
    pub(super) fn suggest(&self, query: &Query, now: u64) -> Vec<&Page> {
        let now = hours(now);
        let ranks = self.ranks().iter().enumerate();
        let possible = ranks.filter(|(_, rank)| query.may_match(&rank.outline));
        let possible =
            possible.map(|(position, rank)| (rank.score(now), rank.last_visit, position));
        let mut possible: BinaryHeap<_> = possible.collect();
        let matching = |place: &Place| {
            let page = self.at(place.2);
            page.filter(|page| query.matches(page.text()) && !self.is_known_search(page))
        };
        let mut found = Vec::new();
        for _ in 0..READ_BY_RANK {
            let best = possible.pop();
            let Some(place) = best.filter(|_| found.len() < CONSIDERED) else {
                break;
            };
            found.extend(matching(&place));
        }
        if found.len() < CONSIDERED {
            // Many pages begin like this, but few go on as the user typed.
            let mut others = possible.into_vec();
            others.sort_unstable_by_key(|(_, _, position)| *position);
            others.retain(|place| matching(place).is_some());
            others.sort_unstable_by(|a, b| b.cmp(a));
            let missing = CONSIDERED - found.len();
            found.extend(others.iter().take(missing).filter_map(matching));
        }
        found.sort_by_key(|page| Reverse(query.begins(&page.address)));
        found.truncate(SUGGESTED);
        found
    }
}
