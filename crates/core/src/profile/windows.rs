//! Which windows a profile opens, and for what.

use meow_ui_protocol::{AppId, TabId, UiEvent};

use super::Profile;
use crate::{
    WindowId,
    engine::{AppWindow, Engine, WindowContent},
    opening::{Addresses, Opening},
    tabs::Place,
    window::Window,
};

impl<E: Engine> Profile<E> {
    /// The ones with a tab bar. The one that was used last comes first.
    pub(super) fn browser_windows(&self) -> impl Iterator<Item = &Window> {
        self.windows.iter().filter(|window| window.app.is_none())
    }

    /// The window that shows an installed website.
    pub(super) fn app_window(&self, app: &AppId) -> Option<WindowId> {
        let mut windows = self.windows.iter();
        let window = windows.find(|window| window.app.as_ref() == Some(app))?;
        Some(window.id)
    }

    pub(super) fn is_app_window(&self, id: WindowId) -> bool {
        self.window(id).is_some_and(|window| window.app.is_some())
    }

    /// Shows what the user wants in a profile that has just opened. That waits until the engine is ready.
    pub(crate) fn begin_with(&mut self, opening: Opening) {
        if let Some(requested) = &mut self.requested {
            requested.push(opening);
        } else if self.open_apps(&opening) {
            self.open_window(opening.addresses.0);
        }
    }

    /// The same in a profile that is already open, whose last window gets the addresses.
    pub(crate) fn launch(&mut self, opening: Opening) {
        if let Some(requested) = &mut self.requested {
            // Something opens anyway.
            if opening != Opening::default() {
                requested.push(opening);
            }
        } else if self.open_apps(&opening) {
            self.launch_addresses(opening.addresses.0);
        }
    }

    /// Returns whether a window with tabs has to follow. An app can be gone although something in the system
    /// still leads to it.
    fn open_apps(&mut self, opening: &Opening) -> bool {
        let mut has_missing = false;
        for app in &opening.apps {
            has_missing |= !self.open_app(app);
        }
        has_missing || opening.has_tabs()
    }

    /// Opens the addresses in a new window, or an empty tab. The first one is active. The window
    /// appears as soon as the interface is ready.
    pub(crate) fn open_window(&mut self, addresses: Vec<String>) {
        if let Some(requested) = &mut self.requested {
            requested.push(Opening {
                addresses: Addresses(addresses),
                apps: Vec::new(),
            });
        } else if let Some(session) = self.memory.last_time.take() {
            self.open_first_window(session, Some(&addresses));
        } else {
            let window = self.open_empty_window();
            if addresses.is_empty() {
                self.open_new_tab_page(window);
            }
            for (index, address) in addresses.iter().enumerate() {
                self.open_tab(window, address, Place::End, index == 0);
            }
        }
    }

    fn open_empty_window(&mut self) -> WindowId {
        let content = WindowContent::Browser;
        let window = self.engine().open_window(self.id(), content, None);
        self.windows.insert(0, Window::new(window));
        window
    }

    /// Opens an installed website in a window of its own, or brings that to the front. Returns whether there
    /// is such a website.
    pub(super) fn open_app(&mut self, id: &AppId) -> bool {
        if let Some(open) = self.app_window(id) {
            if self.window(open).is_some_and(|window| window.shown) {
                self.engine().focus_window(open);
            }
            return true;
        }
        let Some(app) = self.apps.installed.get(id) else {
            return false;
        };
        let Some(described) = app.describe() else {
            return false;
        };
        let (address, place) = (app.address.clone(), app.place.clone());
        let content = WindowContent::App(Box::new(AppWindow {
            id: id.clone(),
            profile: self.id(),
            title: app.title(),
            address: address.clone(),
            icon: described.icon,
        }));
        let window = self.engine().open_window(self.id(), content, place.clone());
        let opened = Window {
            app: Some(id.clone()),
            place,
            ..Window::new(window)
        };
        self.windows.insert(0, opened);
        self.open_tab(window, &address, Place::End, true);
        true
    }

    /// The window for what the page of a tab opens. Apps have no tabs, so one with tabs opens if necessary.
    pub(crate) fn window_for_tabs(&mut self, opener: TabId) -> Option<WindowId> {
        let own = self.window_of(opener)?;
        if !self.is_app_window(own) {
            return Some(own);
        }
        if let Some(open) = self.window_beside_apps() {
            return Some(open);
        }
        match self.memory.last_time.take() {
            Some(session) => Some(self.open_first_window(session, None)),
            None => Some(self.open_empty_window()),
        }
    }

    /// The last window with tabs that stays.
    pub(super) fn window_beside_apps(&self) -> Option<WindowId> {
        let mut windows = self.browser_windows();
        let window = windows.find(|window| window.closing.is_none())?;
        Some(window.id)
    }

    pub(super) fn focus_address_bar(&self, window: WindowId) {
        self.engine().focus_interface(window);
        self.emit(window, &UiEvent::FocusAddressBar);
    }

    pub(super) fn focus_address_bar_if_empty(&self, window: WindowId, tab: TabId) {
        if self.tab(tab).is_some_and(|tab| tab.shown.url.is_empty()) {
            self.focus_address_bar(window);
        }
    }
}
