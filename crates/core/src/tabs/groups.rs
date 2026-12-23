//! Several tabs of a website form a group. They stand next to each other.

use std::{collections::HashMap, mem::take, ops::Range};

use meow_ui_protocol::{GroupName, TabId};

use super::{OpenTab, Tabs};

/// The tabs of a website in a window, as positions.
#[derive(Default)]
struct Members {
    settled: Vec<usize>,
    /// Those that have to move to the others.
    new: Vec<usize>,
}

impl Members {
    fn count(&self) -> usize {
        self.settled.len() + self.new.len()
    }

    fn all(&self) -> impl Iterator<Item = usize> {
        self.settled.iter().chain(&self.new).copied()
    }
}

impl Tabs {
    /// Puts tabs of the same website together, or ends all groups. Returns whether something changed.
    ///
    /// New tabs move to those that were there before, so that a group keeps its place.
    pub(crate) fn arrange(&mut self, has_groups: bool) -> bool {
        let order = has_groups.then(|| self.grouped_order());
        let mut is_changed = false;
        if let Some(order) = &order
            && !order.iter().map(|(index, _)| *index).is_sorted()
        {
            is_changed = true;
            let mut tabs: Vec<_> = take(&mut self.tabs).into_iter().map(Some).collect();
            let ordered = order
                .iter()
                .filter_map(|(index, _)| tabs.get_mut(*index)?.take());
            self.tabs = ordered.collect();
        }
        for (place, tab) in self.tabs.iter_mut().enumerate() {
            let order = order.as_ref().and_then(|order| order.get(place));
            let is_grouped = order.is_some_and(|(_, is_grouped)| *is_grouped);
            tab.is_new_there = false;
            if is_grouped != tab.shown.group.is_some()
                || is_grouped && tab.shown.group != tab.website
            {
                tab.shown.group = tab.website.clone().filter(|_| is_grouped);
                is_changed = true;
            }
        }
        is_changed
    }

    /// The present positions of the tabs in their new order, and whether each one is in a group.
    fn grouped_order(&self) -> Vec<(usize, bool)> {
        let mut websites: HashMap<&GroupName, Members> = HashMap::new();
        for (index, tab) in self.tabs.iter().enumerate() {
            let Some(website) = website_of(tab) else {
                continue;
            };
            let left = index.checked_sub(1).and_then(|left| self.tabs.get(left));
            let mut neighbours = left.into_iter().chain(self.tabs.get(index + 1));
            let is_settled = !tab.is_new_there
                || neighbours.any(|neighbour| website_of(neighbour) == Some(website));
            let members = websites.entry(website).or_default();
            if is_settled {
                members.settled.push(index);
            } else {
                members.new.push(index);
            }
        }
        let mut order = Vec::with_capacity(self.tabs.len());
        for (index, tab) in self.tabs.iter().enumerate() {
            let members = website_of(tab).and_then(|website| websites.get(website));
            match members.filter(|members| members.count() > 1) {
                None => order.push((index, false)),
                Some(members) if members.all().next() == Some(index) => {
                    order.extend(members.all().map(|member| (member, true)));
                }
                Some(_) => {}
            }
        }
        order
    }

    /// Whether a group has only one tab left.
    pub(crate) fn has_single(&self, group: &GroupName) -> bool {
        self.range_of(group).is_some_and(|range| range.len() == 1)
    }

    /// The tab of a group that was used last.
    pub(crate) fn last_used_of(&self, group: &GroupName) -> Option<TabId> {
        let tabs = self.tabs.get(self.range_of(group)?)?.iter();
        tabs.max_by_key(|tab| tab.last_used()).map(OpenTab::id)
    }

    /// Moves a group in front of `before`, or to the end. It keeps its place if `before` is not open.
    /// Returns whether the group exists.
    pub(crate) fn move_group(&mut self, group: &GroupName, before: Option<TabId>) -> bool {
        let Some(range) = self.range_of(group) else {
            return false;
        };
        let start = range.start;
        let target = before.map_or(Some(self.tabs.len()), |before| self.index_of(before));
        let target = match target {
            Some(target) if target >= range.end => target - range.len(),
            Some(target) if target < start => target,
            _ => start,
        };
        let moved: Vec<_> = self.tabs.drain(range).collect();
        let (first, last) = self.places(false);
        let target = self.beside_groups(target.clamp(first, last), target > start);
        self.tabs.splice(target..target, moved);
        true
    }

    pub(super) fn range_of(&self, group: &GroupName) -> Option<Range<usize>> {
        let is_inside = |tab: &OpenTab| tab.shown.group.as_ref() == Some(group);
        let start = self.tabs.iter().position(is_inside)?;
        let count = self
            .tabs
            .iter()
            .skip(start)
            .take_while(|tab| is_inside(tab));
        Some(start..start + count.count())
    }

    /// The same index, or the end or start of a group that would be torn apart there.
    pub(super) fn beside_groups(&self, index: usize, is_moving_right: bool) -> usize {
        let left = index.checked_sub(1).and_then(|left| self.tabs.get(left));
        let is_between = left
            .zip(self.tabs.get(index))
            .is_some_and(|(left, right)| left.is_beside(right));
        let group = left.and_then(|left| left.shown.group.as_ref());
        match group
            .filter(|_| is_between)
            .and_then(|group| self.range_of(group))
        {
            Some(range) if is_moving_right => range.end,
            Some(range) => range.start,
            None => index,
        }
    }
}

/// Pinned tabs stay outside of groups.
fn website_of(tab: &OpenTab) -> Option<&GroupName> {
    tab.website.as_ref().filter(|_| !tab.shown.pinned)
}
