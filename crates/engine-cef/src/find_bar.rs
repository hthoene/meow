//! Searches the page of a tab. The find bar lies above the page in the window of the tab, so it moves
//! and hides with it.

use cef::{
    Browser, BrowserView, CefString, DockingMode, FindHandler, FocusHandler, FocusSource,
    ImplBrowser, ImplBrowserHost, ImplBrowserView, ImplFindHandler, ImplFocusHandler,
    ImplOverlayController, ImplView, ImplWindow, OverlayController, Rect, RuntimeStyle, Size, View,
    Window, WrapFindHandler, WrapFocusHandler, rc::Rc, wrap_find_handler, wrap_focus_handler,
};
use meow_core::{FindResult, FindStep, TabEvent, TabId};

use crate::{
    client::Role,
    early_typing::EarlyTyping,
    popup,
    state::{self, Job, State, post},
    tab::{self, pixels},
    window::BrowserWindow,
};

const PAGE: &str = "meow://ui/find-bar.html";
/// Between the bar and the edges of the page.
const MARGIN: i32 = 8;

#[derive(Clone)]
pub(crate) struct FindBar {
    view: BrowserView,
    overlay: OverlayController,
    /// None until the page has content.
    size: Option<Size>,
    /// Where the current match is on the page.
    current: Option<Rect>,
    /// Has the focus until the page is ready for it.
    early: Option<EarlyTyping>,
}

impl FindBar {
    pub(crate) fn browser(&self) -> Option<Browser> {
        self.view.browser()
    }
}

impl State {
    pub(crate) fn find_bar(&self, id: TabId) -> Option<FindBar> {
        let tabs = self.tabs.borrow();
        tabs.iter().find(|tab| tab.id == id)?.find_bar.clone()
    }

    fn change_find_bar(&self, id: TabId, change: impl FnOnce(&mut FindBar)) {
        let mut tabs = self.tabs.borrow_mut();
        let tab = tabs.iter_mut().find(|tab| tab.id == id);
        if let Some(bar) = tab.and_then(|tab| tab.find_bar.as_mut()) {
            change(bar);
        }
    }

    pub(crate) fn open_find_bar(&self, id: TabId, text: &str) {
        let (Some(window), Some(owner)) = (self.tab_window(id), self.window_of(id)) else {
            return;
        };
        activate(&window);
        let role = Role::FindBar(id);
        let address = format!("{PAGE}#{}", id.0);
        let Some(view) = tab::create_view(&owner.profile, role, &address, RuntimeStyle::ALLOY)
        else {
            return;
        };
        let mut content = View::from(&view);
        let overlay = window.add_overlay_view(Some(&mut content), DockingMode::CUSTOM, 1);
        let bar = overlay.map(|overlay| FindBar {
            view,
            overlay,
            size: None,
            current: None,
            early: EarlyTyping::begin(&window, id, text),
        });
        self.with_tab(id, |tab| tab.find_bar = bar);
        self.command_view(id, "make-room", "yes");
    }

    pub(crate) fn show_find_bar(&self, id: TabId, width: f64, height: f64) {
        let (width, height) = (pixels(width), pixels(height));
        let size = Size { width, height };
        self.change_find_bar(id, |bar| bar.size = Some(size));
        self.place_find_bar(id);
        if let Some(bar) = self.find_bar(id) {
            bar.overlay.set_visible(1);
        }
    }

    pub(crate) fn focus_find_bar(&self, id: TabId) {
        let bar = self.find_bar(id).filter(|bar| bar.size.is_some());
        let is_active = |id| self.window_of(id)?.active.get().map(|active| active == id);
        if let (Some(bar), Some(window), Some(true)) = (bar, self.tab_window(id), is_active(id)) {
            activate(&window);
            bar.view.request_focus();
        }
        let mut early = None;
        self.change_find_bar(id, |bar| early = bar.early.take());
        if let Some(early) = early {
            // CEF moves the focus to a page a moment later. The field still has to take keys until then.
            post(Job::EndEarlyTyping(early));
        }
    }

    /// Whether the user types into the find bar of the visible tab.
    pub(crate) fn is_searching(&self, window: &BrowserWindow) -> bool {
        let bar = || {
            let tab = window.active.get()?;
            let bar = self.find_bar(tab)?;
            let is_active = self.tab_window(tab)?.is_active() != 0;
            let is_early = bar.early.as_ref().is_some_and(EarlyTyping::has_focus);
            Some(is_active && (is_early || bar.view.has_focus() != 0))
        };
        bar() == Some(true)
    }

    pub(crate) fn place_find_bar(&self, id: TabId) {
        let (Some(bar), Some(window)) = (self.find_bar(id), self.tab_window(id)) else {
            return;
        };
        if let Some(size) = &bar.size {
            let page = window.client_area_bounds_in_screen();
            let bounds = bounds(page.width, size, bar.current.as_ref());
            bar.overlay.set_bounds(Some(&bounds));
        }
    }

    pub(crate) fn close_find_bar(&self, id: TabId) {
        let bar = {
            let mut tabs = self.tabs.borrow_mut();
            let tab = tabs.iter_mut().find(|tab| tab.id == id);
            tab.and_then(|tab| tab.find_bar.take())
        };
        self.command_view(id, "make-room", "");
        // The current match stays selected, so that the user can go on from there.
        self.stop_finding(id, false);
        if let Some(bar) = bar {
            // It can be the sender of the message that closes it.
            post(Job::RemoveFindBar(id, bar));
        }
    }

    pub(crate) fn remove_find_bar(&self, id: TabId, bar: &FindBar) {
        let is_early = bar.early.as_ref().is_some_and(EarlyTyping::has_focus);
        let had_focus = is_early || bar.view.has_focus() != 0;
        if let Some(early) = &bar.early {
            early.end();
        }
        bar.overlay.destroy();
        if let Some(page) = self.tab_view(id).filter(|_| had_focus) {
            page.request_focus();
        }
    }

    pub(crate) fn find(&self, id: TabId, text: &str, step: FindStep) {
        let command = match step {
            FindStep::Stay => "find-stay",
            FindStep::Next => "find-next",
            FindStep::Previous => "find-previous",
        };
        if self.command_view(id, command, text) {
            return;
        }
        if let Some(host) = self.tab_browser(id).and_then(|browser| browser.host()) {
            let forward = step != FindStep::Previous;
            let moves = step != FindStep::Stay;
            // Chromium notices a new text by itself. The last argument decides whether the page moves.
            host.find(
                Some(&CefString::from(text)),
                forward.into(),
                0,
                moves.into(),
            );
        }
    }

    /// `current` is where the current match is on the page, which the bar must not cover.
    pub(crate) fn show_matches(&self, id: TabId, result: FindResult, current: Option<Rect>) {
        self.change_find_bar(id, |bar| bar.current = current);
        self.place_find_bar(id);
        self.emit_for_tab(id, TabEvent::FindResult(result));
    }

    pub(crate) fn stop_finding(&self, id: TabId, clears_selection: bool) {
        let kept = if clears_selection { "" } else { "kept" };
        if self.command_view(id, "stop-finding", kept) {
            return;
        }
        if let Some(host) = self.tab_browser(id).and_then(|browser| browser.host()) {
            host.stop_finding(clears_selection.into());
        }
    }
}

/// The address bar can have the focus, which is in another window. Otherwise nothing may happen, because keys
/// can get lost while the system activates a window.
fn activate(window: &Window) {
    if window.is_active() == 0 {
        window.activate();
    }
}

/// At the right edge of the page, or beside the current match if that is there.
fn bounds(page_width: i32, size: &Size, current: Option<&Rect>) -> Rect {
    let width = size.width.min(page_width - 2 * MARGIN).max(1);
    let end = page_width - MARGIN - width;
    let is_covered = |current: &&Rect| {
        current.width > 0
            && current.y < MARGIN + size.height
            && current.y + current.height > MARGIN
            && current.x + current.width > end
    };
    let beside = current
        .filter(is_covered)
        .map(|current| current.x - MARGIN - width);
    Rect {
        x: beside.filter(|x| *x >= MARGIN).unwrap_or(end).min(end),
        y: MARGIN,
        width,
        height: size.height,
    }
}

wrap_focus_handler! {
    pub(crate) struct Focus {
        role: Role,
    }

    impl FocusHandler {
        /// The page wants the focus as soon as it loads. Nobody sees it yet, and it would then miss the
        /// focus when it appears. A card would even take it from the window where the user types.
        fn on_set_focus(&self, _browser: Option<&mut Browser>, source: FocusSource) -> i32 {
            let is_unwanted = match self.role {
                Role::Menu(window) => popup::is_quiet(window),
                _ => true,
            };
            (source == FocusSource::NAVIGATION && is_unwanted).into()
        }
    }
}

wrap_find_handler! {
    pub(crate) struct Matches {
        tab: TabId,
    }

    impl FindHandler {
        fn on_find_result(
            &self,
            _browser: Option<&mut Browser>,
            _identifier: i32,
            count: i32,
            selection: Option<&Rect>,
            current: i32,
            is_final: i32,
        ) {
            // At the beginning, that only means that nothing is counted yet.
            if count <= 0 && is_final == 0 {
                return;
            }
            let number = |value| u32::try_from(value).unwrap_or_default();
            let result = FindResult {
                count: number(count),
                current: number(current),
            };
            state::with(|state| state.show_matches(self.tab, result, selection.cloned()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Size = Size {
        width: 336,
        height: 39,
    };

    #[test]
    fn the_bar_makes_room_for_the_current_match() {
        let left = |page_width, x, y| {
            let current = Rect {
                x,
                y,
                width: 40,
                height: 20,
            };
            bounds(page_width, &SIZE, Some(&current)).x
        };
        assert_eq!(bounds(1000, &SIZE, None).x, 656);
        assert_eq!(left(1000, 700, 20), 356);
        assert_eq!(left(1000, 700, 60), 656);
        assert_eq!(left(1000, 100, 20), 656);
        // There is no space beside it.
        assert_eq!(left(500, 300, 20), 156);
    }

    #[test]
    fn a_narrow_page_gets_a_narrow_bar() {
        let bounds = bounds(200, &SIZE, None);
        assert_eq!((bounds.x, bounds.width), (8, 184));
    }
}
