//! What the user does with bookmarks, and where they appear.

use std::{
    mem::replace,
    thread::{self, JoinHandle},
};

use meow_ui_protocol::{
    Anchor, BookmarkBar, BookmarkCommand, BookmarkId, BookmarkMenu, BookmarkMenuTopic, Menu, TabId,
    UiCommand, UiEvent,
};
use tracing::error;

use super::Profile;
use crate::{
    Engine, ProfileFolder, WindowId, bookmarks::Bookmarks, session::SavedTab, tabs::Place,
    window::MenuTopic,
};

/// More than fit into the widest window, even without names.
const MAX_IN_BAR: usize = 150;

/// The bookmarks on the disk, which are read while the engine starts.
pub(super) enum SavedBookmarks {
    Loading(JoinHandle<Bookmarks>),
    Nothing,
}

impl SavedBookmarks {
    pub(super) fn load(folder: &ProfileFolder) -> Self {
        let file = folder.bookmarks();
        Self::Loading(thread::spawn(move || Bookmarks::open(file)))
    }

    pub(super) fn take(&mut self) -> Bookmarks {
        let Self::Loading(loading) = replace(self, Self::Nothing) else {
            return Bookmarks::default();
        };
        loading.join().unwrap_or_else(|_| {
            error!("cannot load the bookmarks");
            Bookmarks::default()
        })
    }
}

impl<E: Engine> Profile<E> {
    pub(super) fn bookmark_command(&mut self, window: WindowId, command: BookmarkCommand) {
        let is_changed = match command {
            BookmarkCommand::OpenMenu { topic, anchor } => {
                self.open_bookmark_menu(window, topic, anchor);
                false
            }
            BookmarkCommand::RequestMenu { topic } => {
                self.request_bookmark_menu(window, topic);
                false
            }
            BookmarkCommand::DescribeMenu => {
                self.describe_bookmark_menu(window);
                false
            }
            BookmarkCommand::CloseMenu => {
                self.close_menu(window);
                false
            }
            BookmarkCommand::Open { id, new_tab } => {
                self.open_bookmark(window, id, new_tab);
                false
            }
            BookmarkCommand::SaveVisiblePage => {
                let saved = self.save_visible_page(window);
                if let (Some(id), Some(window)) = (saved, self.window_mut(window)) {
                    let topic = BookmarkMenuTopic::Edit { id };
                    window.menu = Some(MenuTopic::Bookmarks(topic));
                }
                saved.is_some()
            }
            BookmarkCommand::Rename { id, name } => self.bookmarks.rename(id, &name.0),
            BookmarkCommand::Move { id, folder, before } => {
                self.bookmarks.move_to(id, folder, before)
            }
            BookmarkCommand::MoveToNewFolder { id, name } => {
                let now = self.now();
                self.bookmarks.wrap_in_folder(id, &name.0, now)
            }
            BookmarkCommand::Remove { id } => self.bookmarks.remove(id),
        };
        if is_changed {
            self.follow_bookmarks();
        }
    }

    fn open_bookmark_menu(&mut self, id: WindowId, topic: BookmarkMenuTopic, anchor: Anchor) {
        let topic = match topic {
            BookmarkMenuTopic::VisiblePage => match self.save_visible_page(id) {
                Some(id) => {
                    self.follow_bookmarks();
                    BookmarkMenuTopic::Edit { id }
                }
                None => BookmarkMenuTopic::All,
            },
            topic => topic,
        };
        let menu = match topic {
            BookmarkMenuTopic::Folder { .. } | BookmarkMenuTopic::Rest { .. } => {
                Menu::BookmarkFolder
            }
            BookmarkMenuTopic::Actions { .. } => Menu::BookmarkActions,
            _ => Menu::Bookmarks,
        };
        if let Some(window) = self.window_mut(id) {
            window.menu = Some(MenuTopic::Bookmarks(topic));
            self.open_popup(id, UiCommand::OpenMenu { menu, anchor });
        }
    }

    pub(super) fn request_bookmark_menu(&self, window: WindowId, topic: BookmarkMenuTopic) {
        self.emit(window, &UiEvent::BookmarkMenuRequested { topic });
    }

    /// What the open menu is about, if it is one with bookmarks.
    fn bookmark_topic(&self, id: WindowId) -> Option<BookmarkMenuTopic> {
        match self.window(id)?.menu {
            Some(MenuTopic::Bookmarks(topic)) => Some(topic),
            _ => None,
        }
    }

    /// Tells the interface which of its buttons has a menu with bookmarks open.
    pub(super) fn change_popup(&mut self, id: WindowId, is_open: bool) {
        let topic = self.bookmark_topic(id).filter(|_| is_open);
        let window = self.window_mut(id);
        if let Some(window) = window.filter(|window| window.shown_bookmarks != topic) {
            window.shown_bookmarks = topic;
            self.emit(id, &UiEvent::BookmarkMenuShown { topic });
        }
    }

    fn describe_bookmark_menu(&mut self, id: WindowId) {
        let Some(topic) = self.bookmark_topic(id) else {
            return;
        };
        let topic = match topic {
            BookmarkMenuTopic::Edit { id } | BookmarkMenuTopic::Remove { id }
                if !self.bookmarks.contains(id) =>
            {
                BookmarkMenuTopic::All
            }
            BookmarkMenuTopic::Folder { id: entry }
            | BookmarkMenuTopic::Rest { first: entry }
            | BookmarkMenuTopic::Actions { id: entry }
                if !self.bookmarks.contains(entry) =>
            {
                self.close_menu(id);
                return;
            }
            topic => topic,
        };
        let page = self.visible_page(id);
        let menu = BookmarkMenu {
            appearance: self.data.settings.get().appearance.clone(),
            topic,
            list: self.bookmarks.describe(),
            can_save: page.is_some(),
            saved: page.and_then(|page| self.bookmarks.find(&page.url)),
        };
        // Other pages of the interface have no use for what can be a long list.
        match serde_json::to_string(&UiEvent::BookmarkMenu { menu: menu.into() }) {
            Ok(message) => self.engine().send_to_menu(id, &message),
            Err(cause) => error!(%cause, "cannot encode the bookmarks"),
        }
    }

    fn open_bookmark(&mut self, window: WindowId, id: BookmarkId, new_tab: bool) {
        let Some(address) = self.bookmarks.address(id).map(str::to_owned) else {
            return;
        };
        let active = self.window(window).and_then(|window| window.tabs.active());
        match active {
            Some(tab) if !new_tab => {
                self.close_menu(window);
                self.enter(tab, &address);
            }
            // The menu stays, because others may follow.
            _ => {
                let place = active.map_or(Place::End, Place::After);
                self.open_tab(window, &address, place, !new_tab);
            }
        }
    }

    /// The page in the visible tab, if it has an address to return to.
    fn visible_page(&self, window: WindowId) -> Option<SavedTab> {
        let tab = self.window(window)?.tabs.active()?;
        self.describe_tab(self.tab(tab)?)
    }

    /// Returns the bookmark of the visible page, which may have existed before.
    fn save_visible_page(&mut self, window: WindowId) -> Option<BookmarkId> {
        let page = self.visible_page(window)?;
        Some(self.bookmarks.find(&page.url).unwrap_or_else(|| {
            let now = (self.shared.environment.clock)();
            let icon = page.icon.as_deref();
            self.bookmarks.add_page(page.url, &page.title, icon, now)
        }))
    }

    /// The website of a tab has a new icon, and so may its bookmark.
    pub(super) fn keep_bookmark_icon(&mut self, tab: TabId) {
        let icon = self.tab(tab).and_then(|tab| {
            let shown = &tab.shown;
            Some((shown.url.clone(), shown.icon.clone()?))
        });
        if icon.is_some_and(|(url, icon)| self.bookmarks.update_icon(&url, &icon)) {
            self.follow_bookmarks();
        }
    }

    /// Stores the bookmarks after a change and shows them in all windows.
    fn follow_bookmarks(&mut self) {
        self.bookmarks.save();
        if self.appearance().layout.bookmark_bar {
            self.show_bookmark_bar();
        }
        let windows: Vec<_> = self.windows.iter().map(|window| window.id).collect();
        for window in windows {
            self.update_page_saved(window);
            let shown = self
                .window(window)
                .and_then(|window| window.shown_bookmarks);
            if shown.is_some() {
                self.describe_bookmark_menu(window);
            }
        }
    }

    /// Tells the interface whether the visible page is a bookmark, if that changed.
    pub(super) fn update_page_saved(&mut self, id: WindowId) {
        let page = self.visible_page(id);
        let saved = page.is_some_and(|page| self.bookmarks.find(&page.url).is_some());
        let window = self.window_mut(id);
        if let Some(window) = window.filter(|window| window.is_page_saved != saved) {
            window.is_page_saved = saved;
            self.emit(id, &UiEvent::PageSavedChanged { saved });
        }
    }

    pub(super) fn bookmark_bar(&self) -> BookmarkBar {
        if self.appearance().layout.bookmark_bar {
            self.bookmarks.describe_bar(MAX_IN_BAR)
        } else {
            BookmarkBar::default()
        }
    }

    pub(super) fn show_bookmark_bar(&self) {
        let bar = self.bookmark_bar();
        self.emit_to_all(&UiEvent::BookmarkBarChanged { bar });
    }

    pub(super) fn toggle_bookmark_bar(&mut self) {
        let mut appearance = self.appearance().clone();
        appearance.layout.bookmark_bar = !appearance.layout.bookmark_bar;
        self.set_appearance(appearance);
    }
}
