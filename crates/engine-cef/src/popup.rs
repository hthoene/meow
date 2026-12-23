//! Small windows below a button of the interface: the popup of an extension, a menu or the panel of a
//! module.
//!
//! Extensions may exchange or remove their popup at any time, and only a page of the extension can
//! ask which one is set. The window therefore starts with the manifest, a page every extension has,
//! and moves on from there. Only then does it become visible.

mod place;
mod window;

use std::cell::{Cell, RefCell};

use cef::{
    Browser, BrowserView, CefString, Frame, ImplBrowser, ImplBrowserHost, ImplBrowserView,
    ImplFrame, ImplView, ImplWindow, Registration, RuntimeStyle, Size, View, Window,
    window_create_top_level,
};
use meow_core::{Anchor, ExtensionId, Menu, WindowEvent, WindowId};

pub(crate) use self::place::MIN_SIZE;
use self::{
    place::{Alignment, MAX_SIZE, Place, bounds, max_menu_size},
    window::PopupWindow,
};
use crate::{
    bridge,
    client::Role,
    interface,
    state::{self, Job, State, post},
    tab,
    window::BrowserWindow,
};

/// How long before the click a popup may close because of it. Windows moves the focus first and tells the
/// interface about the mouse afterwards. Nobody clicks twice in that time.
const FOCUS_MILLISECONDS: f64 = 150.0;

const FIRST_PAGE: &str = "/manifest.json";
/// Where the script ends if the extension has no popup at the moment.
const MISSING: &str = "/manifest.json#no-popup";
/// Without a popup the background worker has to run, because it gets the click instead.
const OPEN_POPUP: &str = "\
chrome.tabs.query({ active: true, lastFocusedWindow: true })
  .then(([tab]) => chrome.action.getPopup(tab ? { tabId: tab.id } : {}))
  .then(async (popup) => {
    if (popup) {
      location.replace(popup);
      return;
    }
    const worker = await navigator.serviceWorker.ready;
    worker.active.postMessage(null);
    location.replace('#no-popup');
  });";

/// How a popup behaves.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    /// It has the focus and closes without it.
    #[default]
    Menu,
    /// It stays until something closes it, also while the user goes on with the page.
    Card { takes_focus: bool },
}

/// The popup of a window of Meow. There is one at a time.
#[derive(Default)]
pub(crate) struct Popup {
    pub(crate) window: RefCell<Option<Window>>,
    view: RefCell<Option<BrowserView>>,
    place: Cell<Option<Place>>,
    /// The first page, which tells the popups of the buttons apart.
    address: RefCell<String>,
    /// When the popup closed because it lost the focus, in milliseconds since 1970.
    lost_focus_at: Cell<Option<f64>>,
    kind: Cell<Kind>,
    /// Where the user is while a card appears that must not take the focus. Showing it always does, on
    /// some systems only later.
    front: RefCell<Option<Window>>,
    is_loaded: Cell<bool>,
    size: Cell<Option<(i32, i32)>>,
    /// CEF reports to the observer as long as this exists.
    pub(crate) click_observer: Cell<Option<Registration>>,
}

impl Popup {
    /// Whether a click on `button` is meant to close the popup at `address`. Mostly it is
    /// closed by then, because the window takes the focus back when the mouse goes down. On some
    /// systems the click arrives first.
    fn is_dismissed_by(&self, address: &str, anchor: &Anchor) -> bool {
        let lost_focus_at = self.lost_focus_at.get();
        // Several buttons can open the same page, such as the folders of the bookmarks bar.
        let place = self.place.get();
        let is_same_button = place.is_some_and(|place| overlap(&place.button, &anchor.button));
        let is_same = is_same_button && *self.address.borrow() == address;
        anchor.pressed_at.is_some_and(|pressed_at| {
            let is_closed_by_click =
                lost_focus_at.is_some_and(|at| at + FOCUS_MILLISECONDS >= pressed_at);
            is_same && (self.is_open() || is_closed_by_click)
        })
    }

    pub(crate) fn browser(&self) -> Option<Browser> {
        self.view.borrow().as_ref()?.browser()
    }

    pub(crate) fn send(&self, message: &str) {
        if let Some(frame) = self.browser().and_then(|browser| browser.main_frame()) {
            bridge::deliver(&frame, message);
        }
    }

    fn is_open(&self) -> bool {
        let window = self.window.borrow();
        self.is_loaded.get()
            && window
                .as_ref()
                .is_some_and(|window| window.is_closed() == 0)
    }
}

/// Whether both are the same button, which can change its width while its menu is open.
fn overlap(one: &meow_core::Rect, other: &meow_core::Rect) -> bool {
    one.x < other.x + other.width
        && other.x < one.x + one.width
        && one.y < other.y + other.height
        && other.y < one.y + one.height
}

pub(crate) fn open_extension(
    state: &State,
    window: &BrowserWindow,
    extension: &ExtensionId,
    anchor: Anchor,
) {
    // Extensions ask for the tab that had the focus last, which can be one of another window.
    let active = window.active.get().and_then(|tab| state.tab_window(tab));
    if let Some(active) = active.filter(|_| state.has_other_window(window)) {
        active.activate();
    }
    let address = format!("chrome-extension://{}{FIRST_PAGE}", extension.0);
    let role = Role::ExtensionPopup(window.id);
    open(window, role, &address, anchor, Alignment::End, Kind::Menu);
}

pub(crate) fn open_menu(window: &BrowserWindow, menu: Menu, anchor: Anchor) {
    let alignment = match menu {
        Menu::Main
        | Menu::Zoom
        | Menu::Profiles
        | Menu::Update
        | Menu::Downloads
        | Menu::CloseWithDownloads
        | Menu::RestartWithDownloads
        | Menu::Bookmarks => Alignment::End,
        Menu::Question | Menu::BookmarkFolder => Alignment::Start,
        Menu::Tabs | Menu::BookmarkActions => Alignment::Pointer,
    };
    let address = interface::menu_page(menu);
    let role = Role::Menu(window.id);
    open(window, role, address, anchor, alignment, Kind::Menu);
}

/// Opens a card at the start of `place`, or moves it there if it is open.
pub(crate) fn show_card(
    window: &BrowserWindow,
    card: Menu,
    place: meow_core::Rect,
    takes_focus: bool,
) {
    let address = interface::menu_page(card);
    let (alignment, kind) = (Alignment::Start, Kind::Card { takes_focus });
    let popup = window.popup.window.borrow().clone();
    let popup = popup.filter(|popup| popup.is_closed() == 0);
    let is_same = *window.popup.address.borrow() == address;
    if let Some(popup) = popup.filter(|_| is_same) {
        let button = place;
        window.popup.place.set(Some(Place { button, alignment }));
        window.popup.kind.set(kind);
        follow_window(window);
        if takes_focus && window.popup.is_loaded.get() {
            window.popup.front.take();
            popup.activate();
        }
    } else {
        let anchor = Anchor {
            button: place,
            pressed_at: None,
        };
        let role = Role::Menu(window.id);
        open(window, role, address, anchor, alignment, kind);
    }
}

/// The window has another size or place now.
pub(crate) fn follow_window(window: &BrowserWindow) {
    if window.popup.kind.get() == Kind::Menu {
        post(Job::ClosePopup(window.id));
    } else if let Some((width, height)) = window.popup.size.get() {
        resize(window, &Size { width, height });
    }
}

pub(crate) fn open_panel(window: &BrowserWindow, address: &str, anchor: Anchor) {
    open(
        window,
        Role::Panel(window.id),
        address,
        anchor,
        Alignment::End,
        Kind::Menu,
    );
}

fn open(
    window: &BrowserWindow,
    role: Role,
    address: &str,
    anchor: Anchor,
    alignment: Alignment,
    kind: Kind,
) {
    let is_dismissed = window.popup.is_dismissed_by(address, &anchor);
    close(window);
    if is_dismissed {
        return;
    }
    let view = tab::create_view(&window.profile, role, address, RuntimeStyle::ALLOY);
    if let Some(view) = view {
        let button = anchor.button;
        window.popup.place.set(Some(Place { button, alignment }));
        window.popup.address.replace(address.to_owned());
        window.popup.lost_focus_at.set(None);
        window.popup.kind.set(kind);
        window.popup.front.take();
        let mut popup = PopupWindow::new(window.id, View::from(&view));
        window.popup.view.replace(Some(view));
        window_create_top_level(Some(&mut popup));
    }
}

fn report(window: &BrowserWindow, is_open: bool) {
    let event = WindowEvent::PopupChanged { is_open };
    state::with(|state| state.emit_for_window(window.id, event));
}

pub(crate) fn close(window: &BrowserWindow) {
    window.popup.click_observer.take();
    window.popup.view.take();
    let popup = window.popup.window.take();
    if let Some(popup) = popup {
        popup.close();
        report(window, false);
    }
}

/// Lets the size of the page decide about the popup. The first page must not take part, because the
/// measured size only grows until a page is loaded.
pub(crate) fn follow_page_size(browser: &Browser) {
    follow_up_to(browser, &MAX_SIZE);
}

/// The same for the page of a menu or panel.
pub(crate) fn follow_menu_size(window: WindowId, browser: &Browser) {
    let window = state::with(|state| state.window(window)).flatten();
    let limit = window.and_then(|window| max_menu_size(&window));
    follow_up_to(browser, &limit.unwrap_or(MAX_SIZE));
}

fn follow_up_to(browser: &Browser, limit: &Size) {
    if let Some(host) = browser.host() {
        host.set_auto_resize_enabled(1, Some(&MIN_SIZE), Some(limit));
    }
}

pub(crate) fn continue_loading(window: WindowId, frame: &Frame) {
    let is_first = is_first_page(&CefString::from(&frame.url()).to_string());
    if is_first && frame.is_main() != 0 {
        frame.execute_java_script(Some(&CefString::from(OPEN_POPUP)), None, 0);
    } else if frame.is_main() != 0 {
        if let Some(window) = state::with(|state| state.window(window)).flatten() {
            window.popup.is_loaded.set(true);
        }
        post(Job::ShowPopup(window));
    }
}

pub(crate) fn is_first_page(address: &str) -> bool {
    address.ends_with(FIRST_PAGE)
}

/// Whether the script found out that the extension has no popup.
pub(crate) fn is_missing(address: &str) -> bool {
    address.ends_with(MISSING)
}

/// Follows the size of the page.
pub(crate) fn resize(window: &BrowserWindow, size: &Size) {
    window.popup.size.set(Some((size.width, size.height)));
    let popup = window.popup.window.borrow().clone();
    if let (Some(popup), Some(bounds)) = (popup, bounds(window, size)) {
        popup.set_bounds(Some(&bounds));
    }
}

/// Shows a menu or panel as soon as its page has content, so that it never flashes empty.
pub(crate) fn show_filled(window: &BrowserWindow, size: &Size) {
    if size.height > MIN_SIZE.height && !window.popup.is_loaded.replace(true) {
        post(Job::ShowPopup(window.id));
    }
}

pub(crate) fn show(window: &BrowserWindow) {
    let popup = window.popup.window.borrow().clone();
    if let Some(popup) = popup.filter(|_| window.popup.is_loaded.get()) {
        let is_quiet = window.popup.kind.get() == Kind::Card { takes_focus: false };
        let front = focused_window(window).filter(|_| is_quiet);
        let takes_focus = front.is_none();
        window.popup.front.replace(front);
        popup.show();
        if takes_focus {
            popup.activate();
        }
        report(window, true);
    }
}

/// The window of the visible tab or the main one, if the user is there.
fn focused_window(window: &BrowserWindow) -> Option<Window> {
    let mut windows = [visible_tab(window), window.native()].into_iter().flatten();
    windows.find(|window| window.is_active() != 0)
}

fn visible_tab(window: &BrowserWindow) -> Option<Window> {
    let tab = window.active.get()?;
    state::with(|state| state.tab_window(tab)).flatten()
}

#[cfg(test)]
mod tests;
