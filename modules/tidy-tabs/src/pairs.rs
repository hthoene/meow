//! Tabs that the user switches back and forth between.

use std::collections::HashMap;

use meow_module_api::tabs::{Timestamp, WindowId};
use serde::{Deserialize, Serialize};

use crate::activity::{DAY, MINUTE};

/// Someone who looks for a tab passes others on the way.
const SHORTEST_LOOK: u64 = 1000;
/// Back and forth twice within this time makes a pair.
const SPAN: u64 = 10 * MINUTE;
/// How long a pair lasts after the last time.
const LIFE: u64 = 3 * DAY;

/// The tab with this key became visible.
#[derive(Clone, Copy)]
struct Look {
    key: u64,
    at: u64,
}

#[derive(Serialize, Deserialize)]
struct Pair {
    first: u64,
    second: u64,
    /// The last time.
    at: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Pairs {
    pairs: Vec<Pair>,
    /// The last four looks in each window.
    #[serde(skip)]
    looks: HashMap<WindowId, Vec<Look>>,
}

impl Pairs {
    /// A tab became visible. Returns whether that changed a pair.
    pub(crate) fn see(&mut self, window: WindowId, key: u64, at: Timestamp) -> bool {
        let looks = self.looks.entry(window).or_default();
        let is_short = |look: &Look| at.0.saturating_sub(look.at) < SHORTEST_LOOK;
        looks.pop_if(|look| is_short(look));
        if looks.last().is_none_or(|look| look.key != key) {
            looks.push(Look { key, at: at.0 });
        }
        let surplus = looks.len().saturating_sub(4);
        looks.drain(..surplus);
        let [first, second, third, fourth] = looks.as_slice() else {
            return false;
        };
        let is_pair = first.key == third.key
            && second.key == fourth.key
            && at.0.saturating_sub(first.at) <= SPAN;
        if is_pair {
            let (first, second) = (first.key, second.key);
            self.pairs.retain(|pair| !pair.is(first, second));
            let at = at.0;
            self.pairs.push(Pair { first, second, at });
        }
        is_pair
    }

    pub(crate) fn forget_old(&mut self, now: Timestamp) {
        self.pairs
            .retain(|pair| now.0.saturating_sub(pair.at) < LIFE);
    }

    /// When the tab or one it belongs to was visible last. `used` knows that of each open tab. The partner
    /// of a partner does not count, because otherwise one tab could keep all.
    pub(crate) fn last_use(&self, key: u64, used: &HashMap<u64, Timestamp>) -> Timestamp {
        let partners = self.pairs.iter().filter_map(|pair| pair.partner(key));
        let times = partners.chain([key]).filter_map(|key| used.get(&key));
        times.max().copied().unwrap_or_default()
    }
}

impl Pair {
    fn is(&self, one: u64, other: u64) -> bool {
        self.partner(one) == Some(other)
    }

    fn partner(&self, key: u64) -> Option<u64> {
        match key {
            _ if key == self.first => Some(self.second),
            _ if key == self.second => Some(self.first),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks at these tabs, one each minute, and returns those that belong to the first one.
    fn partners(keys: &[u64]) -> Vec<u64> {
        let mut pairs = Pairs::default();
        for (key, minute) in keys.iter().zip(1..) {
            pairs.see(WindowId::from_raw(1), *key, Timestamp(minute * MINUTE));
        }
        let pairs = pairs.pairs.iter();
        pairs.filter_map(|pair| pair.partner(keys[0])).collect()
    }

    #[test]
    fn only_going_back_and_forth_twice_makes_a_pair() {
        assert_eq!(partners(&[1, 2, 1, 2]), [2]);
        for ordinary in [
            &[1, 2, 1][..],
            &[1, 2, 3, 1, 2, 3],
            &[1, 2, 3, 2, 1],
            &[1, 2, 1, 3, 1],
        ] {
            assert!(partners(ordinary).is_empty(), "{ordinary:?}");
        }
        // Slowly over the day is something else.
        let mut pairs = Pairs::default();
        for (key, time) in [1, 2, 1, 2].into_iter().zip(1..) {
            pairs.see(WindowId::from_raw(1), key, Timestamp(time * SPAN));
        }
        assert!(pairs.pairs.is_empty());
    }

    #[test]
    fn tabs_on_the_way_and_other_windows_do_not_count() {
        let mut pairs = Pairs::default();
        let (window, other) = (WindowId::from_raw(1), WindowId::from_raw(2));
        for (key, time) in [(1, 0), (2, 5000), (3, 9000), (1, 9500), (3, 15_000)] {
            pairs.see(window, key, Timestamp(time));
            pairs.see(other, 9, Timestamp(time));
        }
        assert!(pairs.see(window, 2, Timestamp(15_200)));
    }

    #[test]
    fn using_one_keeps_the_other_but_not_everything() {
        let mut pairs = Pairs::default();
        let window = WindowId::from_raw(1);
        for (key, minute) in [1, 2, 1, 2, 3, 2, 3].into_iter().zip(1..) {
            pairs.see(window, key, Timestamp(minute * MINUTE));
        }
        let used = [(1, 10), (2, 20), (3, 30)];
        let used = used.map(|(key, time)| (key, Timestamp(time))).into();
        assert_eq!(pairs.last_use(1, &used), Timestamp(20));
        assert_eq!(pairs.last_use(2, &used), Timestamp(30));
        pairs.forget_old(Timestamp(LIFE + 10 * MINUTE));
        assert_eq!(pairs.last_use(1, &used), Timestamp(10));
    }
}
