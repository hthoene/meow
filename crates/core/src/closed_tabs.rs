//! Tabs that were closed a short while ago and can come back.

use std::ops::Range;

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{AccountId, ClosedTab, ClosedTabId, PageAddress};
use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::{
    WindowId, history::FormerTab, session::SavedTab, stored_file::StoredFile, writer::Writer,
};

/// How many the user can see, and how many are stored.
const MAX_TABS: usize = 200;
const MILLISECONDS_PER_HOUR: u64 = 60 * 60 * 1000;
const MILLISECONDS_PER_DAY: u64 = 24 * MILLISECONDS_PER_HOUR;

/// The closed tabs of a profile, the one that was closed last at the end.
#[derive(Default)]
pub(crate) struct ClosedTabs {
    tabs: Vec<Closed>,
    last_id: u32,
    /// None if nothing is stored.
    writer: Option<Writer<Vec<Entry>>>,
}

struct Closed {
    id: ClosedTabId,
    tab: SavedTab,
    at: Timestamp,
    place: Option<FormerPlace>,
}

/// Where a tab was, as long as Meow runs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FormerPlace {
    pub(crate) window: WindowId,
    /// The key of the tab on its left.
    pub(crate) left: Option<u64>,
    pub(crate) index: usize,
}

/// What is stored of a closed tab, and nothing else.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Entry {
    title: String,
    url: String,
    at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    account: Option<AccountId>,
}

impl ClosedTabs {
    pub(crate) fn open(file: StoredFile) -> Self {
        let mut closed = Self::default();
        for Entry {
            title,
            url,
            at,
            account,
        } in load(&file)
        {
            let at = Timestamp(at);
            let tab = SavedTab {
                asked: None,
                key: 0,
                url,
                title,
                icon: None,
                pinned: false,
                last_used: at,
                account,
            };
            closed.push(tab, at, None);
        }
        closed.writer = Some(Writer::new(file, "closed tabs"));
        closed
    }

    pub(crate) fn add(
        &mut self,
        tab: SavedTab,
        now: Timestamp,
        place: Option<FormerPlace>,
    ) -> ClosedTabId {
        let id = self.push(tab, now, place);
        // Many can close together, and all of them have to come back together.
        let is_old = |closed: &&Closed| now.0.saturating_sub(closed.at.0) > MILLISECONDS_PER_HOUR;
        let surplus = self.tabs.len().saturating_sub(MAX_TABS);
        let forgotten = self.tabs.iter().take(surplus).take_while(is_old).count();
        self.tabs.drain(..forgotten);
        id
    }

    fn push(&mut self, tab: SavedTab, at: Timestamp, place: Option<FormerPlace>) -> ClosedTabId {
        self.last_id += 1;
        let id = ClosedTabId(self.last_id);
        self.tabs.push(Closed { id, tab, at, place });
        id
    }

    /// Takes a tab out of the list, or the one that was closed last.
    pub(crate) fn take(
        &mut self,
        id: Option<ClosedTabId>,
    ) -> Option<(SavedTab, Option<FormerPlace>)> {
        let index = match id {
            Some(id) => self.tabs.iter().position(|closed| closed.id == id)?,
            None => self.tabs.len().checked_sub(1)?,
        };
        let Closed { tab, place, .. } = self.tabs.remove(index);
        Some((tab, place))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// The one that was closed last comes first.
    pub(crate) fn describe(&self) -> Vec<ClosedTab> {
        let tabs = self.tabs.iter().rev().take(MAX_TABS);
        tabs.map(|Closed { id, tab, .. }| ClosedTab {
            id: *id,
            title: tab.title.clone(),
            url: PageAddress(tab.url.clone()),
        })
        .collect()
    }

    /// The same for the page with the history.
    pub(crate) fn former(&self) -> Vec<FormerTab> {
        let tabs = self.tabs.iter().rev().take(MAX_TABS);
        tabs.map(|Closed { id, tab, at, .. }| FormerTab {
            id: *id,
            address: tab.url.clone(),
            title: tab.title.clone(),
            icon: tab.icon.clone(),
            at: *at,
        })
        .collect()
    }

    /// Forgets all tabs that closed in this time, or only those with an address. Returns whether there
    /// was something.
    pub(crate) fn forget_closed_in(
        &mut self,
        address: Option<&str>,
        time: Range<Timestamp>,
    ) -> bool {
        let before = self.tabs.len();
        self.tabs.retain(|Closed { tab, at, .. }| {
            let is_meant = address.is_none_or(|address| address == tab.url);
            !(is_meant && time.contains(at))
        });
        self.tabs.len() < before
    }

    /// Forgets tabs that did not close for good.
    pub(crate) fn forget(&mut self, keys: &[u64]) {
        self.tabs.retain(|closed| !keys.contains(&closed.tab.key));
    }

    /// Forgets what is older than that many days. Returns whether there was something.
    pub(crate) fn forget_old(&mut self, now: Timestamp, days: u32) -> bool {
        let limit = u64::from(days) * MILLISECONDS_PER_DAY;
        let before = self.tabs.len();
        self.tabs
            .retain(|closed| now.0.saturating_sub(closed.at.0) < limit);
        self.tabs.len() < before
    }

    /// Stores the list, or an empty one if the user does not want to keep it.
    pub(crate) fn save(&self, keep: bool) {
        let Some(writer) = &self.writer else { return };
        let surplus = self.tabs.len().saturating_sub(MAX_TABS);
        let tabs = self.tabs.iter().skip(surplus).filter(|_| keep);
        let entries = tabs.map(|Closed { tab, at, .. }| Entry {
            title: tab.title.clone(),
            url: tab.url.clone(),
            at: at.0,
            account: tab.account,
        });
        writer.save(entries.collect());
    }
}

fn load(file: &StoredFile) -> Vec<Entry> {
    let read = file.read().unwrap_or_else(|cause| {
        warn!(kind = ?cause.kind(), "cannot read the closed tabs");
        None
    });
    read.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use meow_files::Files;

    use super::*;

    fn tab(address: &str) -> SavedTab {
        SavedTab {
            asked: None,
            key: 7,
            url: address.to_owned(),
            title: "Title".to_owned(),
            icon: Some("data:icon".to_owned()),
            pinned: true,
            last_used: Timestamp(1),
            account: None,
        }
    }

    #[test]
    fn only_title_and_address_are_stored_and_forgotten_after_a_while() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("closed.json");
        let file = StoredFile::new(Files::readable(folder.path().to_owned()), "closed.json");
        let mut closed = ClosedTabs::open(file.clone());
        closed.add(tab("https://a.example/"), Timestamp(0), None);
        closed.add(
            tab("https://b.example/"),
            Timestamp(MILLISECONDS_PER_DAY),
            None,
        );
        closed.save(true);
        drop(closed);
        assert!(!fs::read_to_string(&path).unwrap().contains("data:icon"));

        let mut closed = ClosedTabs::open(file.clone());
        let addresses = |closed: &ClosedTabs| {
            let tabs = closed.describe().into_iter();
            tabs.map(|tab| tab.url.0).collect::<Vec<_>>()
        };
        assert_eq!(
            addresses(&closed),
            ["https://b.example/", "https://a.example/"]
        );
        closed.forget_old(Timestamp(3 * MILLISECONDS_PER_DAY), 3);
        assert_eq!(addresses(&closed), ["https://b.example/"]);
        closed.save(false);
        drop(closed);
        assert!(ClosedTabs::open(file).is_empty());
    }

    #[test]
    fn many_tabs_that_close_together_can_all_come_back() {
        let mut closed = ClosedTabs::default();
        let mut add = |at| closed.add(tab("https://a.example/"), Timestamp(at), None);
        let first = add(0);
        for _ in 0..MAX_TABS {
            add(1);
        }
        assert_eq!(closed.describe().len(), MAX_TABS);
        assert!(closed.take(Some(first)).is_some());

        let second = closed.describe().last().map(|tab| tab.id);
        closed.add(
            tab("https://b.example/"),
            Timestamp(MILLISECONDS_PER_DAY),
            None,
        );
        assert!(closed.take(second).is_none());
    }

    #[test]
    fn a_chosen_tab_comes_back_or_the_last_one() {
        let mut closed = ClosedTabs::default();
        for address in [
            "https://a.example/",
            "https://b.example/",
            "https://c.example/",
        ] {
            closed.add(tab(address), Timestamp(0), None);
        }
        let first = closed.describe()[2].id;
        let mut take = |id| closed.take(id).map(|(tab, _)| tab.url);
        assert_eq!(take(Some(first)).as_deref(), Some("https://a.example/"));
        assert_eq!(take(Some(first)), None);
        assert_eq!(take(None).as_deref(), Some("https://c.example/"));
        assert_eq!(take(None).as_deref(), Some("https://b.example/"));
        assert_eq!(take(None), None);
    }
}
