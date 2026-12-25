//! Where the entries of the main menu lead.

use meow_ui_protocol::{BookmarkMenuTopic, MainMenuEntry, Menu};

use super::Profile;
use crate::{
    WindowId,
    engine::{Engine, EngineTool, FindStep},
};

/// Chromium's own command would open a window of Chrome first, or show an open tab without Meow.
const EXTENSIONS_PAGE: &str = "chrome://extensions/";

impl<E: Engine> Profile<E> {
    pub(super) fn choose_from_main_menu(&mut self, id: WindowId, entry: MainMenuEntry) {
        self.close_menu(id);
        match entry {
            MainMenuEntry::NewWindow => self.open_window(Vec::new()),
            // The application opens it, because it belongs to another profile.
            MainMenuEntry::PrivateWindow => {}
            MainMenuEntry::Bookmarks => self.request_bookmark_menu(id, BookmarkMenuTopic::All),
            MainMenuEntry::History => self.open_history_page(id),
            MainMenuEntry::Downloads => self.open_download_menu(id, Menu::Downloads),
            MainMenuEntry::Extensions => self.open_own_page(id, EXTENSIONS_PAGE, ""),
            MainMenuEntry::FullScreen => self.open_tool(id, EngineTool::FullScreen),
            MainMenuEntry::FindOnPage => self.find_on_page(id),
            MainMenuEntry::Print => self.open_tool(id, EngineTool::Print),
            MainMenuEntry::ClearBrowsingData => self.ask_what_to_clear(id),
        }
    }

    fn find_on_page(&mut self, id: WindowId) {
        if let Some(tab) = self.window(id).and_then(|window| window.tabs.active()) {
            self.request_find(tab, FindStep::Stay);
        }
    }

    fn open_tool(&self, id: WindowId, tool: EngineTool) {
        if let Some(tab) = self.window(id).and_then(|window| window.tabs.active()) {
            self.engine().open_tool(tab, tool);
        }
    }
}
