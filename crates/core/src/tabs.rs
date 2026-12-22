//! The open tabs of a window in the order of the tab bar.

use std::collections::HashMap;

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{EntryName, Tab, TabId};

use crate::route::Route;

/// An open tab together with what only the core knows about it.
#[derive(Clone)]
pub(crate) struct OpenTab {
    /// What the interface shows.
    pub(crate) shown: Tab,
    /// Stays the same when the tab comes back after a restart, unlike its identifier.
    pub(crate) key: u64,
    /// When it was last visible.
    pub(crate) last_used: Timestamp,
    pub(crate) route: Route,
    /// False until a tab of an earlier time is shown. The engine does not know it before that.
    pub(crate) is_in_engine: bool,
}

impl OpenTab {
    /// A tab with a page that is about to load.
    pub(crate) fn new(id: TabId, address: &str, key: u64, now: Timestamp) -> Self {
        Self {
            shown: Tab {
                id,
                title: String::new(),
                url: address.to_owned(),
                icon: None,
                loading: false,
                can_go_back: false,
                can_go_forward: false,
                pinned: false,
                asleep: false,
                gathered: None,
            },
            key,
            last_used: now,
            route: Route::new(address),
            is_in_engine: true,
        }
    }

    /// The same tab, whose page only loads later.
    pub(crate) fn not_loaded(mut self) -> Self {
        self.shown.asleep = true;
        self.is_in_engine = false;
        self
    }

    pub(crate) fn id(&self) -> TabId {
        self.shown.id
    }

    /// Whether it stands in the bar itself.
    pub(crate) fn is_in_bar(&self) -> bool {
        self.shown.gathered.is_none()
    }
}

/// Where a new tab goes. Pinned tabs always stay in front of the others.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Place {
    /// Right of this tab, or at the end if it is not in this window.
    After(TabId),
    At(usize),
    End,
}

#[derive(Default)]
pub(crate) struct Tabs {
    tabs: Vec<OpenTab>,
    active: Option<TabId>,
}

impl Tabs {
    pub(crate) fn all(&self) -> &[OpenTab] {
        &self.tabs
    }

    pub(crate) fn ids(&self) -> impl Iterator<Item = TabId> {
        self.tabs.iter().map(OpenTab::id)
    }

    /// Those that stand in the bar themselves.
    pub(crate) fn in_bar(&self) -> impl DoubleEndedIterator<Item = TabId> {
        let tabs = self.tabs.iter().filter(|tab| tab.is_in_bar());
        tabs.map(OpenTab::id)
    }

    pub(crate) fn active(&self) -> Option<TabId> {
        self.active
    }

    pub(crate) fn get_mut(&mut self, id: TabId) -> Option<&mut OpenTab> {
        self.tabs.iter_mut().find(|tab| tab.id() == id)
    }

    pub(crate) fn get(&self, id: TabId) -> Option<&OpenTab> {
        self.tabs.iter().find(|tab| tab.id() == id)
    }

    /// Adds a tab and returns its index.
    pub(crate) fn insert(&mut self, tab: OpenTab, place: Place) -> usize {
        let wanted = match place {
            Place::After(neighbour) => self.index_of(neighbour).map(|index| index + 1),
            Place::At(index) => Some(index),
            Place::End => None,
        };
        let (first, last) = self.places(tab.shown.pinned);
        let index = wanted.unwrap_or(last).clamp(first, last);
        self.tabs.insert(index, tab);
        index
    }

    /// Returns whether the tab exists.
    pub(crate) fn activate(&mut self, id: TabId, now: Timestamp) -> bool {
        if self.index_of(id).is_none() {
            return false;
        }
        let previous = self.active.replace(id);
        for id in previous.into_iter().chain([id]) {
            if let Some(tab) = self.get_mut(id) {
                tab.last_used = now;
            }
        }
        true
    }

    /// Removes a tab and returns it with its former index. If it was the active one, its right
    /// neighbour in the bar becomes active, or the left one at the end.
    pub(crate) fn remove(&mut self, id: TabId) -> Option<(usize, OpenTab)> {
        let index = self.index_of(id)?;
        let removed = self.tabs.remove(index);
        if self.active == Some(id) {
            let (left, right) = self.tabs.split_at(index);
            let mut in_bar = right.iter().chain(left.iter().rev());
            let neighbour = in_bar.find(|tab| tab.is_in_bar()).or(self.tabs.last());
            self.active = neighbour.map(OpenTab::id);
        }
        Some((index, removed))
    }

    /// Pins or unpins a tab and returns its new index. It becomes the last of the pinned ones or the
    /// first of the others. None if nothing changed.
    pub(crate) fn pin(&mut self, id: TabId, pinned: bool) -> Option<usize> {
        let index = self.index_of(id)?;
        if self.tabs.get(index)?.shown.pinned == pinned {
            return None;
        }
        let mut tab = self.tabs.remove(index);
        tab.shown.pinned = pinned;
        let target = self.pinned_count();
        self.tabs.insert(target, tab);
        Some(target)
    }

    /// The tab `offset` places right of the active one in the bar, starting over at the ends.
    pub(crate) fn relative_to_active(&self, offset: isize) -> Option<TabId> {
        let count = isize::try_from(self.in_bar().count()).ok()?;
        let active = self.in_bar().position(|tab| Some(tab) == self.active)?;
        let active = isize::try_from(active).ok()?;
        let index = usize::try_from((active + offset).checked_rem_euclid(count)?).ok()?;
        self.in_bar().nth(index)
    }

    /// Moves a tab in front of `before`, or to the end, and returns its index. It keeps its place if
    /// `before` is not open.
    pub(crate) fn move_before(&mut self, id: TabId, before: Option<TabId>) -> Option<usize> {
        let index = self.index_of(id)?;
        let target = before.map_or(Some(self.tabs.len()), |before| self.index_of(before));
        // Everything right of the tab moves up once it is taken out.
        let target = match target {
            Some(target) if target > index => target - 1,
            Some(target) => target,
            None => index,
        };
        self.move_to(index, target)
    }

    /// Moves the active tab by `offset` places in the bar and returns it with its index, unless it would
    /// leave the row.
    pub(crate) fn move_active(&mut self, offset: isize) -> Option<(TabId, usize)> {
        let active = self.active?;
        let index = self.index_of(active)?;
        let place = self.in_bar().position(|tab| tab == active)?;
        let other = self.in_bar().nth(place.checked_add_signed(offset)?)?;
        let target = self.index_of(other)?;
        let target = self.move_to(index, target)?;
        (target != index).then_some((active, target))
    }

    /// Returns the index it ended up at, because pinned tabs and the others do not mix.
    fn move_to(&mut self, index: usize, target: usize) -> Option<usize> {
        let is_pinned = self.tabs.get(index)?.shown.pinned;
        let tab = self.tabs.remove(index);
        let (first, last) = self.places(is_pinned);
        let target = target.clamp(first, last);
        self.tabs.insert(target, tab);
        Some(target)
    }

    pub(crate) fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id() == id)
    }

    /// Moves tabs into an entry or back into the bar. Returns those that changed.
    pub(crate) fn gather(&mut self, ids: &[TabId], name: Option<&EntryName>) -> Vec<TabId> {
        let mut changed = Vec::new();
        for tab in &mut self.tabs {
            if ids.contains(&tab.id()) && tab.shown.gathered.as_ref() != name {
                tab.shown.gathered = name.cloned();
                changed.push(tab.id());
            }
        }
        changed
    }

    /// Those that are gathered although they are visible or pinned, or alone in their entry unless it
    /// `keeps_single` ones.
    pub(crate) fn wrongly_gathered(&self, keeps_single: bool) -> Vec<TabId> {
        let mut counts = HashMap::new();
        let must_be_in_bar = |tab: &OpenTab| tab.shown.pinned || self.active == Some(tab.id());
        for tab in self.tabs.iter().filter(|tab| !must_be_in_bar(tab)) {
            if let Some(name) = &tab.shown.gathered {
                *counts.entry(name).or_insert(0) += 1;
            }
        }
        let is_wrong = |tab: &&OpenTab| {
            let name = tab.shown.gathered.as_ref();
            name.is_some_and(|name| {
                must_be_in_bar(tab) || !keeps_single && counts.get(name) == Some(&1)
            })
        };
        self.tabs.iter().filter(is_wrong).map(OpenTab::id).collect()
    }

    fn pinned_count(&self) -> usize {
        self.tabs.iter().take_while(|tab| tab.shown.pinned).count()
    }

    /// The first and the last index at which a tab can be added.
    fn places(&self, pinned: bool) -> (usize, usize) {
        let pinned_count = self.pinned_count();
        if pinned {
            (0, pinned_count)
        } else {
            (pinned_count, self.tabs.len())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Timestamp = Timestamp(1);

    fn tab(id: u32) -> OpenTab {
        OpenTab::new(TabId(id), "", id.into(), NOW)
    }

    fn tabs(ids: &[u32], active: u32) -> Tabs {
        let mut tabs = Tabs::default();
        for id in ids {
            tabs.insert(tab(*id), Place::End);
        }
        tabs.activate(TabId(active), NOW);
        tabs
    }

    fn order(tabs: &Tabs) -> Vec<u32> {
        tabs.ids().map(|id| id.0).collect()
    }

    #[test]
    fn a_tab_opened_by_a_page_appears_next_to_it() {
        let mut tabs = tabs(&[1, 2, 3], 1);
        assert_eq!(tabs.insert(tab(4), Place::After(TabId(1))), 1);
        assert_eq!(order(&tabs), [1, 4, 2, 3]);
    }

    #[test]
    fn closing_the_active_tab_activates_a_neighbour() {
        let mut tabs = tabs(&[1, 2, 3], 2);
        tabs.remove(TabId(2));
        assert_eq!(tabs.active(), Some(TabId(3)));
        tabs.remove(TabId(3));
        assert_eq!(tabs.active(), Some(TabId(1)));
        tabs.remove(TabId(1));
        assert_eq!(tabs.active(), None);
    }

    #[test]
    fn closing_another_tab_keeps_the_active_one() {
        let mut tabs = tabs(&[1, 2], 2);
        assert!(tabs.remove(TabId(1)).is_some());
        assert!(tabs.remove(TabId(1)).is_none());
        assert_eq!(tabs.active(), Some(TabId(2)));
    }

    #[test]
    fn a_tab_moves_in_front_of_another_or_to_the_end() {
        let mut tabs = tabs(&[1, 2, 3, 4], 2);
        assert_eq!(tabs.move_before(TabId(1), Some(TabId(4))), Some(2));
        assert_eq!(order(&tabs), [2, 3, 1, 4]);
        assert_eq!(tabs.move_before(TabId(4), Some(TabId(2))), Some(0));
        assert_eq!(order(&tabs), [4, 2, 3, 1]);
        assert_eq!(tabs.move_before(TabId(4), None), Some(3));
        assert_eq!(order(&tabs), [2, 3, 1, 4]);
        assert_eq!(tabs.active(), Some(TabId(2)));
    }

    #[test]
    fn a_tab_stays_if_its_new_neighbour_is_gone() {
        let mut tabs = tabs(&[1, 2, 3], 1);
        assert_eq!(tabs.move_before(TabId(2), Some(TabId(9))), Some(1));
        assert_eq!(tabs.move_before(TabId(2), Some(TabId(2))), Some(1));
        assert_eq!(tabs.move_before(TabId(9), None), None);
        assert_eq!(order(&tabs), [1, 2, 3]);
    }

    #[test]
    fn the_active_tab_moves_up_to_the_ends() {
        let mut tabs = tabs(&[1, 2, 3], 2);
        assert_eq!(tabs.move_active(1), Some((TabId(2), 2)));
        assert_eq!(tabs.move_active(1), None);
        assert_eq!(order(&tabs), [1, 3, 2]);
        tabs.move_active(-1);
        tabs.move_active(-1);
        assert_eq!(tabs.move_active(-1), None);
        assert_eq!(order(&tabs), [2, 1, 3]);
    }

    #[test]
    fn pinned_tabs_stay_in_front() {
        let mut tabs = tabs(&[1, 2, 3, 4], 2);
        assert_eq!(tabs.pin(TabId(3), true), Some(0));
        assert_eq!(tabs.pin(TabId(2), true), Some(1));
        assert_eq!(tabs.pin(TabId(2), true), None);
        assert_eq!(order(&tabs), [3, 2, 1, 4]);
        // Neither moves nor new tabs mix them with the others.
        assert_eq!(tabs.move_before(TabId(4), Some(TabId(3))), Some(2));
        assert_eq!(tabs.move_before(TabId(3), None), Some(1));
        assert_eq!(order(&tabs), [2, 3, 4, 1]);
        assert_eq!(tabs.insert(tab(5), Place::After(TabId(2))), 2);
        tabs.activate(TabId(3), NOW);
        assert_eq!(tabs.move_active(1), None);
        assert_eq!(tabs.pin(TabId(2), false), Some(1));
        assert_eq!(order(&tabs), [3, 2, 5, 4, 1]);
    }

    #[test]
    fn switching_counts_as_use_of_both_tabs() {
        let mut tabs = tabs(&[1, 2, 3], 1);
        tabs.activate(TabId(2), Timestamp(5));
        let used: Vec<_> = tabs.all().iter().map(|tab| tab.last_used.0).collect();
        assert_eq!(used, [5, 5, 1]);
    }

    #[test]
    fn switching_starts_over_at_the_ends() {
        let tabs = tabs(&[1, 2, 3], 3);
        assert_eq!(tabs.relative_to_active(1), Some(TabId(1)));
        assert_eq!(tabs.relative_to_active(-1), Some(TabId(2)));
        assert_eq!(Tabs::default().relative_to_active(1), None);
    }

    #[test]
    fn the_keyboard_and_neighbours_leave_out_gathered_tabs() {
        let mut tabs = tabs(&[1, 2, 3, 4, 5], 3);
        let name = EntryName("example.org".to_owned());
        assert_eq!(
            tabs.gather(&[TabId(2), TabId(4)], Some(&name)),
            [TabId(2), TabId(4)]
        );
        assert_eq!(tabs.wrongly_gathered(false), []);
        assert_eq!(tabs.relative_to_active(1), Some(TabId(5)));
        assert_eq!(tabs.relative_to_active(-1), Some(TabId(1)));
        assert_eq!(tabs.move_active(1), Some((TabId(3), 4)));
        assert_eq!(order(&tabs), [1, 2, 4, 5, 3]);
        tabs.remove(TabId(3));
        assert_eq!(tabs.active(), Some(TabId(5)));
        tabs.remove(TabId(5));
        assert_eq!(tabs.active(), Some(TabId(1)));

        // Once one of them is visible, the other one is alone.
        tabs.activate(TabId(2), NOW);
        assert_eq!(tabs.wrongly_gathered(false), [TabId(2), TabId(4)]);
        assert_eq!(tabs.wrongly_gathered(true), [TabId(2)]);
    }
}
