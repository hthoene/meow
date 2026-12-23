//! Small windows below a button of the interface: the popup of an extension, a menu or the panel of a
//! module.
//!
//! Extensions may exchange or remove their popup at any time, and only a page of the extension can
//! ask which one is set. The window therefore starts with the manifest, a page every extension has,
//! and moves on from there. Only then does it become visible.

use std::{
    cell::{Cell, RefCell},
    time::{SystemTime, UNIX_EPOCH},
};

use cef::{
    Browser, BrowserView, CefString, Frame, ImplBrowser, ImplBrowserHost, ImplBrowserView,
    ImplFrame, ImplPanel, ImplPanelDelegate, ImplView, ImplViewDelegate, ImplWindow,
    ImplWindowDelegate, Rect, Registration, RuntimeStyle, Size, View, Window, WindowDelegate,
    WrapWindowDelegate, rc::Rc, window_create_top_level, wrap_window_delegate,
};
use meow_core::{Anchor, ExtensionId, Menu, WindowEvent, WindowId};

use crate::{
    client::Role,
    interface,
    state::{self, Job, State, post},
    tab,
    window::{BrowserWindow, set_icon},
};

/// The limits Chrome has for popups.
pub(crate) const MIN_SIZE: Size = Size {
    width: 25,
    height: 25,
};
pub(crate) const MAX_SIZE: Size = Size {
    width: 800,
    height: 600,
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
    is_loaded: Cell<bool>,
    size: Cell<Option<(i32, i32)>>,
    /// CEF reports to the observer as long as this exists.
    pub(crate) click_observer: Cell<Option<Registration>>,
}

/// Where a popup appears, always inside the window.
#[derive(Clone, Copy)]
struct Place {
    button: meow_core::Rect,
    alignment: Alignment,
}

#[derive(Clone, Copy)]
enum Alignment {
    /// Below a button at the right side of the window, ending at the same edge.
    End,
    /// Below a button, starting at the same edge.
    Start,
    /// Like `Start`, or at the pointer. It moves up if there is no space below.
    Pointer,
}

impl Popup {
    /// Whether a click on `button` is meant to close the popup at `address`. Mostly it is
    /// closed by then, because the window takes the focus back when the mouse goes down. On some
    /// systems the click arrives first.
    fn is_dismissed_by(&self, address: &str, anchor: &Anchor) -> bool {
        let lost_focus_at = self.lost_focus_at.get();
        // Several buttons can open the same page, such as the folders of the bookmarks bar.
        let place = self.place.get();
        let is_same_button = place.is_some_and(|place| place.button == anchor.button);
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

    fn is_open(&self) -> bool {
        let window = self.window.borrow();
        self.is_loaded.get()
            && window
                .as_ref()
                .is_some_and(|window| window.is_closed() == 0)
    }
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
    open(window, role, &address, anchor, Alignment::End);
}

pub(crate) fn open_menu(window: &BrowserWindow, menu: Menu, anchor: Anchor) {
    let alignment = match menu {
        Menu::Profiles
        | Menu::Update
        | Menu::Downloads
        | Menu::CloseWithDownloads
        | Menu::RestartWithDownloads
        | Menu::Bookmarks => Alignment::End,
        Menu::BookmarkFolder => Alignment::Start,
        Menu::Tabs | Menu::BookmarkActions => Alignment::Pointer,
    };
    let address = interface::menu_page(menu);
    open(window, Role::Menu(window.id), address, anchor, alignment);
}

pub(crate) fn open_panel(window: &BrowserWindow, address: &str, anchor: Anchor) {
    open(
        window,
        Role::Panel(window.id),
        address,
        anchor,
        Alignment::End,
    );
}

fn open(window: &BrowserWindow, role: Role, address: &str, anchor: Anchor, alignment: Alignment) {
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
        let mut popup = PopupWindow::new(window.id, View::from(&view));
        window.popup.view.replace(Some(view));
        window_create_top_level(Some(&mut popup));
        report(window, true);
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
    if let Some(host) = browser.host() {
        host.set_auto_resize_enabled(1, Some(&MIN_SIZE), Some(&MAX_SIZE));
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
        popup.show();
        popup.activate();
    }
}

fn bounds(window: &BrowserWindow, size: &Size) -> Option<Rect> {
    let Place { button, alignment } = window.popup.place.get()?;
    let window = window.native()?.client_area_bounds_in_screen();
    let below = tab::pixels(button.y + button.height);
    let (x, y) = match alignment {
        Alignment::End => (tab::pixels(button.x + button.width) - size.width, below),
        Alignment::Start => (tab::pixels(button.x), below),
        Alignment::Pointer => {
            let limit = (window.height - size.height).max(0);
            (tab::pixels(button.x), below.min(limit))
        }
    };
    let limit = (window.width - size.width).max(0);
    Some(Rect {
        x: window.x + x.clamp(0, limit),
        y: window.y + y,
        width: size.width,
        height: size.height,
    })
}

/// The clock of the interface.
fn milliseconds_since_1970() -> f64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    elapsed.unwrap_or_default().as_secs_f64() * 1000.0
}

wrap_window_delegate! {
    struct PopupWindow {
        owner: WindowId,
        view: View,
    }

    impl ViewDelegate {
        /// On Linux, windows that the user cannot resize only accept this size.
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            state::with(|state| state.window(self.owner)?.popup.size.get())
                .flatten()
                .map_or(MIN_SIZE, |(width, height)| Size { width, height })
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }

        fn is_frameless(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn parent_window(
            &self,
            _window: Option<&mut Window>,
            _is_menu: Option<&mut i32>,
            _can_activate_menu: Option<&mut i32>,
        ) -> Option<Window> {
            state::with(|state| state.window(self.owner)?.native()).flatten()
        }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            state::with(|state| bounds(&*state.window(self.owner)?, &MIN_SIZE))
                .flatten()
                .unwrap_or_default()
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            if let Some(owner) = state::with(|state| state.window(self.owner)).flatten() {
                owner.popup.is_loaded.set(false);
                owner.popup.size.set(None);
                owner.popup.window.replace(Some(window.clone()));
            }
            window.set_to_fill_layout();
            set_icon(window);
            window.add_child_view(Some(&mut self.view.clone()));
        }

        fn on_window_activation_changed(&self, window: Option<&mut Window>, active: i32) {
            // An older popup may still report this while the next one opens.
            let owner = state::with(|state| state.window(self.owner)).flatten();
            let current = owner.filter(|owner| {
                let popup = owner.popup.window.borrow().clone();
                popup.zip(window).is_some_and(|(popup, window)| {
                    popup.is_same(Some(&mut View::from(&*window))) != 0
                })
            });
            if let Some(owner) = current.filter(|_| active == 0) {
                owner.popup.lost_focus_at.set(Some(milliseconds_since_1970()));
                post(Job::ClosePopup(self.owner));
            }
            post(Job::ReportWindow(self.owner));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_that_took_the_focus_from_a_menu_only_closes_it() {
        let button = |x| meow_core::Rect {
            x,
            y: 40.0,
            width: 30.0,
            height: 30.0,
        };
        let click = |pressed_at| Anchor {
            button: button(100.0),
            pressed_at,
        };
        let popup = Popup::default();
        popup.place.set(Some(Place {
            button: button(100.0),
            alignment: Alignment::End,
        }));
        popup.address.replace("meow://ui/menu.html".to_owned());
        assert!(!popup.is_dismissed_by("meow://ui/menu.html", &click(Some(1000.0))));

        popup.lost_focus_at.set(Some(1000.4));
        assert!(popup.is_dismissed_by("meow://ui/menu.html", &click(Some(1000.0))));
        // On Windows, the focus is gone before the click arrives.
        assert!(popup.is_dismissed_by("meow://ui/menu.html", &click(Some(1020.0))));
        // A click beside the menu closed it before, or another button was pressed.
        assert!(!popup.is_dismissed_by("meow://ui/menu.html", &click(Some(1200.0))));
        assert!(!popup.is_dismissed_by("meow://ui/other.html", &click(Some(1000.0))));
        let neighbour = Anchor {
            button: button(130.0),
            pressed_at: Some(1000.0),
        };
        assert!(!popup.is_dismissed_by("meow://ui/menu.html", &neighbour));
        // The keyboard always opens it.
        assert!(!popup.is_dismissed_by("meow://ui/menu.html", &click(None)));
    }
}
