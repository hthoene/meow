//! Places the windows of the tabs on the main part of their window.

use cef::{
    Browser, BrowserView, CefString, ImplBrowserView, ImplDisplay, ImplView, ImplWindow, Rect,
    Size, Window,
};
use meow_core::{Insets, TabEvent, TabId, WindowId};

use super::State;
use crate::{canvas, tab::pixels, window::BrowserWindow};

/// The edge of the main window that stays free, because the user resizes the window there.
const RESIZE_EDGE: i32 = 4;

impl BrowserWindow {
    /// Where the page goes, in coordinates of the screen.
    pub(crate) fn page_area(&self) -> Rect {
        let Some(window) = self.native() else {
            return Rect::default();
        };
        let edge = if window.is_maximized() != 0 || window.is_fullscreen() != 0 {
            0
        } else {
            RESIZE_EDGE
        };
        page_area(
            &window.client_area_bounds_in_screen(),
            self.insets.get(),
            edge,
        )
    }

    fn tab_area(&self, tab: &Window) -> Rect {
        tab.display()
            .filter(|_| tab.is_fullscreen() != 0)
            .map_or_else(|| self.page_area(), |display| display.bounds())
    }
}

impl State {
    pub(crate) fn set_insets(&self, window: &BrowserWindow, insets: Insets) {
        window.insets.set(insets);
        self.layout(window);
    }

    /// Hidden tabs follow when they are shown.
    pub(crate) fn layout(&self, window: &BrowserWindow) {
        let Some(tab) = window.active.get().and_then(|id| self.tab_window(id)) else {
            return;
        };
        // Only Windows and macOS enlarge a window for the full screen on their own.
        if tab.is_fullscreen() == 0 || cfg!(target_os = "linux") {
            tab.set_bounds(Some(&window.tab_area(&tab)));
        }
    }

    /// Whether these bounds of the active tab are not the ones it should have.
    pub(crate) fn is_misplaced(&self, id: TabId, bounds: Option<&Rect>) -> bool {
        let owner = self.window_of(id);
        let Some(owner) = owner.filter(|owner| owner.active.get() == Some(id)) else {
            return false;
        };
        let (Some(bounds), Some(tab)) = (bounds, self.tab_window(id)) else {
            return false;
        };
        let area = owner.page_area();
        tab.is_fullscreen() == 0
            && (bounds.x, bounds.y, bounds.width, bounds.height)
                != (area.x, area.y, area.width, area.height)
    }

    pub(crate) fn tab_size(&self, id: TabId) -> Size {
        let Some(owner) = self.window_of(id) else {
            return Size::default();
        };
        let area = self
            .tab_window(id)
            .map_or_else(|| owner.page_area(), |tab| owner.tab_area(&tab));
        Size {
            width: area.width,
            height: area.height,
        }
    }

    pub(crate) fn show_tab(&self, id: TabId) {
        let (Some(window), Some(owner)) = (self.tab_window(id), self.window_of(id)) else {
            return;
        };
        let previous = owner.active.replace(Some(id));
        self.forget_background(id);
        self.layout(&owner);
        // The new page covers the old one before that disappears, so the background never flashes.
        canvas::show_window(&window);
        window.activate();
        if let Some(view) = self.tab_view(id) {
            view.request_focus();
        }
        if let Some(previous) = previous.filter(|previous| *previous != id)
            && let Some(previous) = self.tab_window(previous)
        {
            previous.hide();
        }
        let title = self.title(id);
        // An app keeps its name until its page has a title.
        let has_title = !title.is_empty() || owner.app().is_none();
        if let Some(window) = owner.native().filter(|_| has_title) {
            window.set_title(Some(&CefString::from(title.as_str())));
        }
        self.report_zoom(id);
    }

    /// Chromium knows every tab as a window of its own and can bring a hidden one to the front.
    pub(crate) fn report_shown(&self, id: TabId) {
        let is_active = |owner: &BrowserWindow| owner.active.get() == Some(id);
        // The system may report the activation of a tab that is hidden again.
        let is_visible = |window: Window| window.is_visible() != 0;
        if self.window_of(id).is_some_and(|owner| !is_active(&owner))
            && self.tab_window(id).is_some_and(is_visible)
        {
            self.emit_for_tab(id, TabEvent::Shown);
        }
    }

    /// Hides the page of a window whose visible tab has none.
    pub(crate) fn show_nothing(&self, window: WindowId) {
        let Some(owner) = self.window(window) else {
            return;
        };
        let previous = owner.active.take();
        if let Some(window) = owner.native() {
            window.set_title(None);
        }
        if let Some(previous) = previous.and_then(|tab| self.tab_window(tab)) {
            previous.hide();
            // The keyboard must not go on with a page that nobody sees.
            owner.focus_interface();
        }
    }

    /// The system shows the title of the active page, for example in the task bar.
    pub(crate) fn show_title(&self, id: TabId, title: &CefString) {
        if let Some(tab) = self.tabs.borrow_mut().iter_mut().find(|tab| tab.id == id) {
            // A clone would point to the text of CEF, which is gone after the call.
            tab.title = title.to_string();
        }
        let owner = self.window_of(id);
        let owner = owner.filter(|owner| owner.active.get() == Some(id));
        if let Some(window) = owner.and_then(|owner| owner.native()) {
            window.set_title(Some(title));
        }
    }

    fn title(&self, id: TabId) -> String {
        let tabs = self.tabs.borrow();
        tabs.iter()
            .find(|tab| tab.id == id)
            .map_or_default(|tab| tab.title.clone())
    }

    /// Stores the window and returns the view that belongs into it.
    pub(crate) fn set_tab_window(&self, id: TabId, window: &Window) -> Option<BrowserView> {
        let mut tabs = self.tabs.borrow_mut();
        let tab = tabs.iter_mut().find(|tab| tab.id == id)?;
        tab.window = Some(window.clone());
        Some(tab.view.clone())
    }

    pub(crate) fn tab_window(&self, id: TabId) -> Option<Window> {
        let tabs = self.tabs.borrow();
        tabs.iter().find(|tab| tab.id == id)?.window.clone()
    }

    pub(crate) fn tab_view(&self, id: TabId) -> Option<BrowserView> {
        let tabs = self.tabs.borrow();
        let tab = tabs.iter().find(|tab| tab.id == id)?;
        Some(tab.view.clone())
    }

    pub(crate) fn tab_browser(&self, id: TabId) -> Option<Browser> {
        self.tab_view(id)?.browser()
    }
}

fn page_area(window: &Rect, insets: Insets, edge: i32) -> Rect {
    let left = pixels(insets.left).max(edge);
    let top = pixels(insets.top).max(edge);
    let right = pixels(insets.right).max(edge);
    let bottom = pixels(insets.bottom).max(edge);
    Rect {
        x: window.x + left,
        y: window.y + top,
        width: (window.width - left - right).max(1),
        height: (window.height - top - bottom).max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_leave_space_for_the_interface_and_the_edge() {
        let window = Rect {
            x: 100,
            y: 50,
            width: 1000,
            height: 700,
        };
        let insets = Insets {
            top: 80.4,
            left: 200.0,
            ..Insets::default()
        };
        let area = page_area(&window, insets, 4);
        assert_eq!((area.x, area.y), (300, 130));
        assert_eq!((area.width, area.height), (796, 616));
        let area = page_area(&window, Insets::default(), 0);
        assert_eq!((area.width, area.height), (1000, 700));
    }
}
