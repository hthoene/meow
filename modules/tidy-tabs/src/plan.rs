//! Which tabs move together, which ones fall asleep and which ones close.

use std::collections::{BTreeMap, HashMap};

use meow_module_api::tabs::{TabId, TabInfo, Timestamp, WindowId};
use url::Url;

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

/// Tabs that go into the entry with this name.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub(crate) name: String,
    pub(crate) tabs: Vec<TabId>,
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

    /// The entries that get further tabs. One tab alone needs none.
    pub(crate) fn to_gather(&self, tabs: &[TabInfo]) -> Vec<Entry> {
        let Some(limit) = self.options.gather_after else {
            return Vec::new();
        };
        let ages = self.ages(tabs, SHORTEST_BREAK);
        let mut entries: BTreeMap<(WindowId, String), (Vec<TabId>, usize)> = BTreeMap::new();
        for tab in tabs.iter().filter(|tab| !tab.pinned && !tab.active) {
            let Some(name) = website(&tab.url) else {
                continue;
            };
            let is_inside = tab.gathered.as_ref() == Some(&name);
            let is_old = ages.get(&tab.id).is_some_and(|age| *age >= limit);
            if is_inside || is_old {
                let (new, count) = entries.entry((tab.window, name)).or_default();
                *count += 1;
                if !is_inside {
                    new.push(tab.id);
                }
            }
        }
        let entries = entries.into_iter();
        let useful = entries.filter(|(_, (new, count))| *count > 1 && !new.is_empty());
        useful
            .map(|((_, name), (tabs, _))| Entry { name, tabs })
            .collect()
    }
}

/// The name of a website, which differs for each port of the same computer.
fn website(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    let host = url
        .host_str()
        .filter(|_| url.scheme().starts_with("http"))?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    Some(match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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
    fn old_tabs_of_a_website_share_an_entry() {
        let mut other_window = tab(9, "https://a.example/", 1);
        other_window.window = WindowId::from_raw(2);
        let tabs = [
            tab(1, "https://www.a.example/1", 97),
            tab(2, "https://a.example/2", 97),
            tab(3, "https://a.example/3", 99),
            tab(4, "https://single.example/", 1),
            tab(5, "https://a.example/pinned", 1).pinned(true),
            tab(6, "https://a.example/visible", 1).active(true),
            tab(7, "about:blank", 1),
            other_window,
        ];
        let options = Options::default();
        with(&options, |situation| {
            let entries = situation.to_gather(&tabs);
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].name, "a.example");
            assert_eq!(ids(&entries[0].tabs), [1, 2]);
        });
        let gathered = tab(1, "https://a.example/1", 97).gathered("a.example".to_owned());
        with(&options, |situation| {
            let second = tab(2, "https://a.example/2", 97);
            let entries = situation.to_gather(&[gathered.clone(), second]);
            assert_eq!(ids(&entries[0].tabs), [2]);
            assert!(situation.to_gather(&[gathered]).is_empty());
        });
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
            gather_after: None,
            ..options
        };
        with(&options, |situation| {
            assert!(situation.to_close(&tabs).is_empty());
            assert!(situation.to_gather(&tabs).is_empty());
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

    #[test]
    fn each_port_of_a_computer_is_a_website() {
        let name = |address| website(address);
        assert_eq!(
            name("http://localhost:3000/a").as_deref(),
            Some("localhost:3000")
        );
        assert_eq!(
            name("https://www.example.org/").as_deref(),
            Some("example.org")
        );
        for other in ["about:blank", "file:///home", "chrome://version", ""] {
            assert_eq!(name(other), None);
        }
    }
}
