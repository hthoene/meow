//! What Chrome itself offers for the page of a tab.

use cef::{ImplBrowser, ImplBrowserHost, ImplView, ImplWindow, WindowOpenDisposition};
use meow_core::{EngineTool, TabId};

use crate::{
    chrome_keys::{CLEAR_BROWSING_DATA, FIND, FULLSCREEN, PRINT, SHOW_HISTORY},
    state::{Job, State, post},
};

// From `cef_command_ids.h`, which the crate does not contain.
const MANAGE_EXTENSIONS: i32 = 40022;

const fn command(tool: EngineTool) -> i32 {
    match tool {
        EngineTool::Find => FIND,
        EngineTool::Print => PRINT,
        EngineTool::FullScreen => FULLSCREEN,
        EngineTool::History => SHOW_HISTORY,
        EngineTool::Extensions => MANAGE_EXTENSIONS,
        EngineTool::ClearBrowsingData => CLEAR_BROWSING_DATA,
    }
}

impl State {
    pub(crate) fn open_tool(&self, tab: TabId, tool: EngineTool) {
        // The user goes on there, for example with the text to look for.
        if let Some(window) = self.tab_window(tab) {
            window.activate();
        }
        if let Some(view) = self.tab_view(tab) {
            view.request_focus();
        }
        // The page only gets the focus after this call and would take it away from the tool.
        post(Job::StartTool(tab, tool));
    }

    pub(crate) fn start_tool(&self, tab: TabId, tool: EngineTool) {
        if let Some(host) = self.tab_browser(tab).and_then(|browser| browser.host()) {
            host.execute_chrome_command(command(tool), WindowOpenDisposition::CURRENT_TAB);
        }
    }
}
