//! The open tabs of a window in the order of the tab bar.

use meow_ui_protocol::{Tab, TabId};

#[derive(Default)]
pub(crate) struct Tabs {
    tabs: Vec<Tab>,
    active: Option<TabId>,
}

impl Tabs {
    pub(crate) fn all(&self) -> &[Tab] {
        &self.tabs
    }

    pub(crate) fn active(&self) -> Option<TabId> {
        self.active
    }

    pub(crate) fn get_mut(&mut self, id: TabId) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    pub(crate) fn get(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    /// Adds an empty tab right of `opener`, or at the end, and returns its index.
    pub(crate) fn insert(&mut self, id: TabId, opener: Option<TabId>) -> usize {
        let index = opener
            .and_then(|opener| self.index_of(opener))
            .map_or(self.tabs.len(), |index| index + 1);
        self.tabs.insert(
            index,
            Tab {
                id,
                title: String::new(),
                url: String::new(),
                icon: None,
                loading: false,
                can_go_back: false,
                can_go_forward: false,
            },
        );
        index
    }

    /// Returns whether the tab exists.
    pub(crate) fn activate(&mut self, id: TabId) -> bool {
        let exists = self.index_of(id).is_some();
        if exists {
            self.active = Some(id);
        }
        exists
    }

    /// Removes a tab and returns whether it existed. If it was the active one, its right neighbour
    /// becomes active, or the left one at the end.
    pub(crate) fn remove(&mut self, id: TabId) -> bool {
        let Some(index) = self.index_of(id) else {
            return false;
        };
        self.tabs.remove(index);
        if self.active == Some(id) {
            let neighbour = self.tabs.get(index).or_else(|| self.tabs.last());
            self.active = neighbour.map(|tab| tab.id);
        }
        true
    }

    /// The tab `offset` places right of the active one, starting over at the ends.
    pub(crate) fn relative_to_active(&self, offset: isize) -> Option<TabId> {
        let count = isize::try_from(self.tabs.len()).ok()?;
        let active = isize::try_from(self.index_of(self.active?)?).ok()?;
        let index = usize::try_from((active + offset).checked_rem_euclid(count)?).ok()?;
        self.tabs.get(index).map(|tab| tab.id)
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
        self.move_to(index, target);
        Some(target)
    }

    /// Moves the active tab by `offset` places and returns it with its index, unless it would leave
    /// the row.
    pub(crate) fn move_active(&mut self, offset: isize) -> Option<(TabId, usize)> {
        let active = self.active?;
        let index = self.index_of(active)?;
        let target = index.checked_add_signed(offset)?;
        if target >= self.tabs.len() {
            return None;
        }
        self.move_to(index, target);
        Some((active, target))
    }

    fn move_to(&mut self, index: usize, target: usize) {
        let tab = self.tabs.remove(index);
        self.tabs.insert(target, tab);
    }

    fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tabs(ids: &[u32], active: u32) -> Tabs {
        let mut tabs = Tabs::default();
        for id in ids {
            tabs.insert(TabId(*id), None);
        }
        tabs.activate(TabId(active));
        tabs
    }

    fn order(tabs: &Tabs) -> Vec<u32> {
        tabs.all().iter().map(|tab| tab.id.0).collect()
    }

    #[test]
    fn a_tab_opened_by_a_page_appears_next_to_it() {
        let mut tabs = tabs(&[1, 2, 3], 1);
        assert_eq!(tabs.insert(TabId(4), Some(TabId(1))), 1);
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
        assert!(tabs.remove(TabId(1)));
        assert!(!tabs.remove(TabId(1)));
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
    fn switching_starts_over_at_the_ends() {
        let tabs = tabs(&[1, 2, 3], 3);
        assert_eq!(tabs.relative_to_active(1), Some(TabId(1)));
        assert_eq!(tabs.relative_to_active(-1), Some(TabId(2)));
        assert_eq!(Tabs::default().relative_to_active(1), None);
    }
}
