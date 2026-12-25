//! The open tabs of a window in the order of the tab bar.

mod groups;

use meow_module_api::tabs::Timestamp;
use meow_ui_protocol::{AccountId, FindInput, FindResult, GroupName, Tab, TabId, TabMedia, Zoom};

use crate::{
    engine::PageFailure,
    profile::OpenQuestion,
    route::Route,
    website::{website, website_name},
};

/// What the user looks for on the page of a tab.
#[derive(Clone, Default)]
pub(crate) struct Search {
    /// Whether the tab has a find bar.
    pub(crate) is_open: bool,
    /// Whether the bar has everything that the user typed before it had the keyboard focus.
    pub(crate) is_ready: bool,
    /// Its text stays for the next time.
    pub(crate) input: FindInput,
    pub(crate) result: Option<FindResult>,
}

/// An open tab together with what only the core knows about it.
#[derive(Clone)]
pub(crate) struct OpenTab {
    /// What the interface shows.
    pub(crate) shown: Tab,
    /// Stays the same when the tab comes back after a restart, unlike its identifier.
    pub(crate) key: u64,
    pub(crate) route: Route,
    /// The account whose place in the second storage the page uses. None if it uses the storage of the profile,
    /// like the first account of every website.
    pub(crate) account: Option<AccountId>,
    /// The last address in the history, and since when.
    pub(crate) visit: Option<(String, Timestamp)>,
    /// Why there is no page.
    pub(crate) failure: Option<PageFailure>,
    /// The last question of the current page about another program.
    pub(crate) program_question: Option<u32>,
    /// What the current page asks, the oldest first.
    pub(crate) questions: Vec<OpenQuestion>,
    pub(crate) search: Search,
    /// False until a tab of an earlier time is shown. The engine does not know it before that.
    pub(crate) is_in_engine: bool,
    /// Tabs with the same one belong together.
    pub(crate) website: Option<GroupName>,
    /// Whether it still has to move to the others of its website, unless it is beside one of them.
    pub(crate) is_new_there: bool,
}

impl OpenTab {
    /// A tab with a page that is about to load.
    pub(crate) fn new(id: TabId, address: &str, key: u64, now: Timestamp) -> Self {
        Self {
            shown: Tab {
                id,
                title: String::new(),
                url: address.to_owned(),
                website: website_name(address),
                account: None,
                connection: None,
                icon: None,
                loading: false,
                can_go_back: false,
                can_go_forward: false,
                pinned: false,
                asleep: false,
                group: None,
                last_used: now.0,
                question: None,
                blocked_popups: Vec::new(),
                installable: false,
                zoom: Zoom::default(),
                media: TabMedia::default(),
                unresponsive: false,
            },
            key,
            route: Route::new(address),
            account: None,
            visit: None,
            failure: None,
            program_question: None,
            questions: Vec::new(),
            search: Search::default(),
            is_in_engine: true,
            website: website(address),
            is_new_there: true,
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

    /// When it was last visible.
    pub(crate) fn last_used(&self) -> Timestamp {
        Timestamp(self.shown.last_used)
    }

    pub(crate) fn use_at(&mut self, now: Timestamp) {
        self.shown.last_used = now.0;
    }

    /// Whether both are in the same group.
    fn is_beside(&self, other: &Self) -> bool {
        self.shown.group.is_some() && self.shown.group == other.shown.group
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

    pub(crate) fn ids(&self) -> impl DoubleEndedIterator<Item = TabId> {
        self.tabs.iter().map(OpenTab::id)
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
                tab.use_at(now);
            }
        }
        true
    }

    /// Removes a tab and returns it with its former index. If it was the active one, its right
    /// neighbour becomes active, or the left one at the end of its group or of the bar.
    pub(crate) fn remove(&mut self, id: TabId) -> Option<(usize, OpenTab)> {
        let index = self.index_of(id)?;
        let removed = self.tabs.remove(index);
        if self.active == Some(id) {
            let (left, right) = self.tabs.split_at(index);
            let neighbours = || right.first().into_iter().chain(left.last());
            let of_group = neighbours().find(|tab| tab.is_beside(&removed));
            self.active = of_group.or(neighbours().next()).map(OpenTab::id);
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
        tab.is_new_there = true;
        let target = self.pinned_count();
        self.tabs.insert(target, tab);
        Some(target)
    }

    /// The tab `offset` places right of the active one, starting over at the ends.
    pub(crate) fn relative_to_active(&self, offset: isize) -> Option<TabId> {
        let count = isize::try_from(self.tabs.len()).ok()?;
        let active = isize::try_from(self.index_of(self.active?)?).ok()?;
        let index = usize::try_from((active + offset).checked_rem_euclid(count)?).ok()?;
        self.tabs.get(index).map(OpenTab::id)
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

    /// Moves the active tab by `offset` places and returns it with its index, unless it would leave its
    /// group or the row. It passes a whole group at once.
    pub(crate) fn move_active(&mut self, offset: isize) -> Option<(TabId, usize)> {
        let active = self.active?;
        let index = self.index_of(active)?;
        let target = index.checked_add_signed(offset)?;
        let target = self.move_to(index, target)?;
        (target != index).then_some((active, target))
    }

    /// Returns the index it ended up at, because neither pinned tabs nor groups mix with the others.
    fn move_to(&mut self, index: usize, target: usize) -> Option<usize> {
        self.tabs.get(index)?;
        let tab = self.tabs.remove(index);
        let group = tab.shown.group.as_ref();
        let own = group.and_then(|group| self.range_of(group));
        let target = if let Some(own) = own {
            target.clamp(own.start, own.end)
        } else {
            let (first, last) = self.places(tab.shown.pinned);
            self.beside_groups(target.clamp(first, last), target > index)
        };
        self.tabs.insert(target, tab);
        Some(target)
    }

    pub(crate) fn index_of(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id() == id)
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
mod tests;
