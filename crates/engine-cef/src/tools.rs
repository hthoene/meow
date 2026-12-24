//! What Chrome itself offers for the page of a tab.

use cef::{ImplBrowser, ImplBrowserHost, ImplView, ImplWindow, WindowOpenDisposition};
use meow_core::{EngineTool, TabId};

use crate::state::{Job, State, post};

// From `cef_command_ids.h`, which the crate does not contain.
const RELOAD_BYPASSING_CACHE: i32 = 33007;
const FULLSCREEN: i32 = 34030;
pub(crate) const VIEW_SOURCE: i32 = 35002;
pub(crate) const PRINT: i32 = 35003;
pub(crate) const SAVE_PAGE: i32 = 35004;
const OPEN_FILE: i32 = 40000;
const DEV_TOOLS_CONSOLE: i32 = 40005;
const MANAGE_EXTENSIONS: i32 = 40022;
const DEV_TOOLS_INSPECT: i32 = 40023;
const DEV_TOOLS_TOGGLE: i32 = 40237;
const TASK_MANAGER: i32 = 40286;

const fn command(tool: EngineTool) -> i32 {
    match tool {
        EngineTool::Print => PRINT,
        EngineTool::FullScreen => FULLSCREEN,
        EngineTool::Extensions => MANAGE_EXTENSIONS,
        EngineTool::ReloadCompletely => RELOAD_BYPASSING_CACHE,
        EngineTool::SavePage => SAVE_PAGE,
        EngineTool::OpenFile => OPEN_FILE,
        EngineTool::PageSource => VIEW_SOURCE,
        EngineTool::DeveloperTools => DEV_TOOLS_TOGGLE,
        EngineTool::Console => DEV_TOOLS_CONSOLE,
        EngineTool::InspectElement => DEV_TOOLS_INSPECT,
        EngineTool::TaskManager => TASK_MANAGER,
    }
}

impl State {
    pub(crate) fn open_tool(&self, tab: TabId, tool: EngineTool) {
        // The user goes on there, for example with the printer to choose.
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
