//! The windows and which one belongs to what.

use std::{rc::Rc, sync::Arc};

use cef::{Browser, CefString, ImplBrowser, ImplFrame, ImplView, ImplWindow, Window};
use meow_core::{
    Kept, ModulePlace, ProfileId, TabEvent, TabId, WindowContent, WindowEvent, WindowId,
    WindowPlace, WindowState,
};

use super::State;
use crate::{
    bridge,
    client::Role,
    deliveries, popup,
    window::{self, BrowserWindow, placement},
};

impl State {
    /// Creates a hidden window together with the interface.
    pub(crate) fn open_window(
        &self,
        profile: ProfileId,
        content: WindowContent,
        place: Option<WindowPlace>,
    ) -> WindowId {
        let id = WindowId(self.last_window_id.get() + 1);
        self.last_window_id.set(id.0);
        if let Some(profile) = self.profile(profile) {
            let window = Rc::new(BrowserWindow::new(id, profile, content, place));
            self.windows.borrow_mut().push(window);
            window::create(id);
        }
        id
    }

    pub(crate) fn window(&self, id: WindowId) -> Option<Rc<BrowserWindow>> {
        let windows = self.windows.borrow();
        windows.iter().find(|window| window.id == id).cloned()
    }

    #[cfg(not(target_os = "macos"))]
    pub(crate) fn windows_with_tabs(&self) -> Vec<Rc<BrowserWindow>> {
        let windows = self.windows.borrow();
        let with_tabs = |window: &&Rc<BrowserWindow>| window.content == WindowContent::Browser;
        windows.iter().filter(with_tabs).cloned().collect()
    }

    pub(crate) fn windows_of(&self, profile: ProfileId) -> Vec<Rc<BrowserWindow>> {
        let windows = self.windows.borrow();
        let own = windows.iter().filter(|window| window.profile.id == profile);
        own.cloned().collect()
    }

    /// The window that shows this tab.
    pub(crate) fn window_of(&self, tab: TabId) -> Option<Rc<BrowserWindow>> {
        let tabs = self.tabs.borrow();
        let tab = tabs.iter().find(|known| known.id == tab)?;
        Some(Rc::clone(&tab.owner))
    }

    /// The window a browser belongs to. Those of Chrome belong to none.
    pub(crate) fn window_of_role(&self, role: Role) -> Option<Rc<BrowserWindow>> {
        match role {
            Role::Interface(window)
            | Role::ExtensionPopup(window)
            | Role::Menu(window)
            | Role::Panel(window)
            | Role::Floating(window, _) => self.window(window),
            Role::Tab(tab) | Role::FindBar(tab) => self.window_of(tab),
            Role::HiddenPage(_) | Role::BackgroundPage(..) | Role::Chrome => None,
        }
    }

    /// The window that was opened before this one, if it is visible.
    pub(crate) fn previous_window(&self, id: WindowId) -> Option<Window> {
        let windows = self.windows.borrow();
        let mut others = windows.iter().rev().filter(|window| window.id != id);
        let previous = others.find_map(|window| window.native());
        drop(windows);
        previous.filter(|window| window.is_visible() != 0)
    }

    /// Whether the profile has a second window.
    pub(crate) fn has_other_window(&self, window: &BrowserWindow) -> bool {
        let windows = self.windows.borrow();
        let mut others = windows.iter().filter(|other| other.id != window.id);
        others.any(|other| other.profile.id == window.profile.id)
    }

    /// The system destroyed the window.
    pub(crate) fn forget_window(&self, id: WindowId) {
        let window = {
            let mut windows = self.windows.borrow_mut();
            let position = windows.iter().position(|window| window.id == id);
            position.map(|position| windows.remove(position))
        };
        if window.is_some() {
            self.emit_for_window(id, WindowEvent::Closed);
        }
    }

    /// Closes all pages, which may ask the user to stay unless `force` is set. The window follows
    /// once none is left.
    pub(crate) fn close_window(&self, window: &BrowserWindow, force: bool) {
        popup::close(window);
        for floating in window.floating() {
            floating.close();
        }
        self.cancel_calls(window.id);
        let tabs = self.tabs_of(window.id);
        for tab in &tabs {
            self.close_tab(*tab, force);
        }
        if tabs.is_empty()
            && !self.keep_window(window)
            && let Some(window) = window.native()
        {
            window.close();
        }
    }

    pub(crate) fn tabs_of(&self, window: WindowId) -> Vec<TabId> {
        let tabs = self.tabs.borrow();
        let own = tabs.iter().filter(|tab| tab.owner.id == window);
        own.map(|tab| tab.id).collect()
    }

    /// A page of the interface is ready to talk.
    pub(crate) fn receive_from_interface(&self, role: Role, browser: &Browser, message: String) {
        let Some(window) = self.window_of_role(role) else {
            return;
        };
        window.add_interface_page(browser);
        self.emit_for_window(window.id, WindowEvent::InterfaceMessage(message));
    }

    /// Only the core knows which module that is.
    pub(crate) fn receive_from_module_page(&self, role: Role, address: String, json: String) {
        match role {
            Role::Tab(tab) => {
                self.emit_for_tab(tab, TabEvent::ModulePageMessage { address, json });
            }
            Role::Panel(window) => {
                self.emit_for_window(window, WindowEvent::PanelMessage { address, json });
            }
            _ => {}
        }
    }

    pub(crate) fn send_to_module_page(
        &self,
        place: ModulePlace,
        module: &str,
        message: &str,
        kept: Arc<Kept>,
    ) {
        let browser = match place {
            ModulePlace::Tab(tab) => self.tab_browser(tab),
            ModulePlace::Panel(window) => self
                .window(window)
                .and_then(|window| window.popup.browser()),
        };
        let Some(browser) = browser else { return };
        if let Some(frame) = browser.main_frame()
            && bridge::deliver_to_module(&frame, module, message)
            && kept.is_limited()
        {
            let browser = browser.identifier();
            let number = self.deliveries.borrow_mut().add(browser, kept);
            deliveries::ask(&frame, number);
        }
    }

    /// All windows of the system that together are one for the user.
    pub(crate) fn native_windows(&self, window: &BrowserWindow) -> Vec<Window> {
        let mut parts: Vec<Window> = window.popup.window.borrow().iter().cloned().collect();
        let tabs = self.tabs.borrow();
        let own = tabs.iter().filter(|tab| tab.owner.id == window.id);
        parts.extend(own.filter_map(|tab| tab.window.clone()));
        parts.extend(window.floating().iter().filter_map(|it| it.window()));
        parts.extend(window.native());
        parts
    }

    /// The visible tab of the window that the user works in.
    pub(crate) fn focused_tab(&self) -> Option<TabId> {
        let windows = self.windows.borrow().clone();
        let is_active = |window: Option<Window>| window.is_some_and(|it| it.is_active() != 0);
        windows.iter().find_map(|window| {
            let tab = window.active.get()?;
            let is_focused = is_active(window.native()) || is_active(self.tab_window(tab));
            is_focused.then_some(tab)
        })
    }

    pub(super) fn report_window(&self, window: &BrowserWindow) {
        let Some(main) = window.native() else { return };
        let parts = self.native_windows(window);
        let state = WindowState {
            maximized: main.is_maximized() != 0,
            focused: parts.iter().any(|part| part.is_active() != 0),
            hidden_edge: placement::hidden_edge(&main),
        };
        self.emit_for_window(window.id, WindowEvent::Changed(state));
        if let Some(place) = window.placement.changed(&main) {
            self.emit_for_window(window.id, WindowEvent::Placed(place));
        }
        if state.focused {
            self.begin_watch();
        }
        self.report_shown_tab(window);
    }
}

impl BrowserWindow {
    fn add_interface_page(&self, browser: &Browser) {
        let mut pages = self.interface_pages.borrow_mut();
        let is_known = |page: &Browser| page.identifier() == browser.identifier();
        if !pages.iter().any(is_known) {
            pages.push(browser.clone());
        }
    }

    pub(crate) fn send_to_interface(&self, message: &str) {
        let pages = self.interface_pages.borrow().clone();
        for frame in pages.iter().filter_map(ImplBrowser::main_frame) {
            bridge::deliver(&frame, message);
        }
    }

    /// Only to the pages of the interface whose address begins like this.
    pub(crate) fn send_to_page(&self, address: &str, message: &str) {
        let pages = self.interface_pages.borrow().clone();
        for frame in pages.iter().filter_map(ImplBrowser::main_frame) {
            if CefString::from(&frame.url())
                .to_string()
                .starts_with(address)
            {
                bridge::deliver(&frame, message);
            }
        }
    }
}
