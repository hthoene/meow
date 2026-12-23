//! Brings back closed tabs.

use meow_ui_protocol::{ClosedTabId, TabId};

use super::Profile;
use crate::{WindowId, closed_tabs::FormerPlace, engine::Engine, session::SavedTab, tabs::Place};

impl<E: Engine> Profile<E> {
    /// Brings back this tab, or the one that was closed last, to its place.
    pub(super) fn reopen_tab(&mut self, window: WindowId, id: Option<ClosedTabId>) {
        let Some((tab, place)) = self.memory.closed.take(id) else {
            return;
        };
        self.save_closed_tabs();
        let (target, tab) = self.bring_back(window, tab, place);
        self.arrange(target);
        self.activate(tab);
        if target != window {
            self.engine().focus_window(target);
        }
    }

    /// Puts a closed tab at its place, or into `window` if that is gone. Returns where it is.
    pub(super) fn bring_back(
        &mut self,
        window: WindowId,
        tab: SavedTab,
        place: Option<FormerPlace>,
    ) -> (WindowId, TabId) {
        let mut tab = tab.open(self.engine().next_tab_id());
        if tab.key == 0 {
            tab.key = self.next_key();
        }
        let place = place.filter(|place| self.has_window(place.window));
        let target = place.map_or(window, |place| place.window);
        let id = tab.id();
        self.put(target, tab, self.place_of(place));
        (target, id)
    }

    fn place_of(&self, former: Option<FormerPlace>) -> Place {
        let Some(former) = former else {
            return Place::End;
        };
        let window = self.window(former.window);
        let mut tabs = window.iter().flat_map(|window| window.tabs.all());
        let left = tabs.find(|tab| Some(tab.key) == former.left);
        left.map_or(Place::At(former.index), |left| Place::After(left.id()))
    }
}
