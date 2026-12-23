//! Which tabs fall asleep and which ones close.

use std::collections::HashMap;

use meow_module_api::tabs::{TabId, TabInfo, Timestamp};

use crate::{
    activity::{Activity, SHORTEST_BREAK},
    options::Options,
    pairs::Pairs,
};

/// What the module knows at the moment.
pub(crate) struct Situation<'a> {
    pub(crate) options: &'a Options,
    pub(crate) activity: &'a Activity,
    pub(crate) pairs: &'a Pairs,
    pub(crate) now: Timestamp,
}

impl Situation<'_> {
    /// The time without use of each tab, in milliseconds. `limit` is what counts of a break.
    fn ages(&self, tabs: &[TabInfo], limit: u64) -> HashMap<TabId, u64> {
        let used = tabs.iter().map(|tab| (tab.key, tab.last_active)).collect();
        let ages = tabs.iter().map(|tab| {
            let last = if self.options.keeps_together && !tab.pinned {
                self.pairs.last_use(tab.key, &used)
            } else {
                tab.last_active
            };
            (tab.id, self.activity.age(last, self.now, limit))
        });
        ages.collect()
    }

    pub(crate) fn to_close(&self, tabs: &[TabInfo]) -> Vec<TabId> {
        let Some(limit) = self.options.close_after else {
            return Vec::new();
        };
        let ages = self.ages(tabs, self.options.longest_break);
        let old = tabs.iter().filter(|tab| !tab.pinned && !tab.active);
        old.map(|tab| tab.id)
            .filter(|tab| ages.get(tab).is_some_and(|age| *age >= limit))
            .collect()
    }

    /// Pinned tabs stay awake unless the user wants otherwise, so that mail and chat pages keep notifying.
    pub(crate) fn to_sleep(&self, tabs: &[TabInfo]) -> Vec<TabId> {
        let Some(limit) = self.options.sleep_after else {
            return Vec::new();
        };
        let ages = self.ages(tabs, SHORTEST_BREAK);
        let awake = tabs.iter().filter(|tab| !tab.active && !tab.asleep);
        let allowed = awake.filter(|tab| !tab.pinned || self.options.pinned_sleep);
        allowed
            .map(|tab| tab.id)
            .filter(|tab| ages.get(tab).is_some_and(|age| *age >= limit))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use meow_module_api::tabs::WindowId;

    use crate::activity::{DAY, HOUR};

    fn tab(id: u64, url: &str, last_active: u64) -> TabInfo {
        TabInfo::new(TabId::from_raw(id), WindowId::from_raw(1))
            .url(url)
            .key(id)
            .last_active(Timestamp(last_active * HOUR))
    }

    fn with(options: &Options, check: impl FnOnce(&Situation<'_>)) {
        check(&Situation {
            options,
            activity: &Activity::default(),
            pairs: &Pairs::default(),
            now: Timestamp(100 * HOUR),
        });
    }

    fn ids(tabs: &[TabId]) -> Vec<u64> {
        tabs.iter().map(|tab| tab.raw()).collect()
    }

    #[test]
    fn a_tab_closes_after_a_day_unless_it_is_pinned_or_visible() {
        let tabs = [
            tab(1, "https://a.example/", 76),
            tab(2, "https://a.example/", 77),
            tab(3, "https://a.example/", 1).pinned(true),
            tab(4, "https://a.example/", 1).active(true),
        ];
        let options = Options::default();
        assert_eq!(options.close_after, Some(DAY));
        with(&options, |situation| {
            assert_eq!(ids(&situation.to_close(&tabs)), [1]);
        });
        let options = Options {
            close_after: None,
            ..options
        };
        with(&options, |situation| {
            assert!(situation.to_close(&tabs).is_empty());
        });
    }

    #[test]
    fn a_tab_sleeps_after_two_hours_and_a_pinned_one_only_if_allowed() {
        let tabs = [
            tab(1, "https://a.example/", 98),
            tab(2, "https://a.example/", 99),
            tab(3, "https://a.example/", 1).pinned(true),
            tab(4, "https://a.example/", 1).active(true),
            tab(5, "https://a.example/", 1).asleep(true),
        ];
        let options = Options::default();
        with(&options, |situation| {
            assert_eq!(ids(&situation.to_sleep(&tabs)), [1]);
        });
        let options = Options {
            pinned_sleep: true,
            ..options
        };
        with(&options, |situation| {
            assert_eq!(ids(&situation.to_sleep(&tabs)), [1, 3]);
        });
        let options = Options {
            sleep_after: None,
            ..options
        };
        with(&options, |situation| {
            assert!(situation.to_sleep(&tabs).is_empty());
        });
    }
}
