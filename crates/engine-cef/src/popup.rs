//! Small windows below a button of the interface: the popup of an extension or the menu for profiles.
//!
//! Extensions may exchange or remove their popup at any time, and only a page of the extension can
//! ask which one is set. The window therefore starts with the manifest, a page every extension has,
//! and moves on from there. Only then does it become visible.

use std::cell::{Cell, RefCell};

use cef::{
    Browser, CefString, Frame, ImplBrowser, ImplBrowserHost, ImplFrame, ImplPanel,
    ImplPanelDelegate, ImplView, ImplViewDelegate, ImplWindow, ImplWindowDelegate, Rect,
    Registration, RuntimeStyle, Size, View, Window, WindowDelegate, WrapWindowDelegate, rc::Rc,
    window_create_top_level, wrap_window_delegate,
};
use meow_core::{ExtensionId, WindowId};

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
    anchor: Cell<Option<meow_core::Rect>>,
    is_loaded: Cell<bool>,
    size: Cell<Option<(i32, i32)>>,
    /// CEF reports to the observer as long as this exists.
    pub(crate) click_observer: Cell<Option<Registration>>,
}

pub(crate) fn open_extension(
    state: &State,
    window: &BrowserWindow,
    extension: &ExtensionId,
    anchor: meow_core::Rect,
) {
    // Extensions ask for the tab that had the focus last, which can be one of another window.
    let active = window.active.get().and_then(|tab| state.tab_window(tab));
    if let Some(active) = active.filter(|_| state.has_other_window(window)) {
        active.activate();
    }
    let address = format!("chrome-extension://{}{FIRST_PAGE}", extension.0);
    open(window, Role::ExtensionPopup(window.id), &address, anchor);
}

pub(crate) fn open_menu(window: &BrowserWindow, anchor: meow_core::Rect) {
    let role = Role::ProfileMenu(window.id);
    open(window, role, interface::PROFILE_MENU, anchor);
}

fn open(window: &BrowserWindow, role: Role, address: &str, anchor: meow_core::Rect) {
    close(window);
    let view = tab::create_view(&window.profile, role, address, RuntimeStyle::ALLOY);
    if let Some(view) = view {
        window.popup.anchor.set(Some(anchor));
        let mut popup = PopupWindow::new(window.id, View::from(&view));
        window_create_top_level(Some(&mut popup));
    }
}

pub(crate) fn close(window: &BrowserWindow) {
    window.popup.click_observer.take();
    let popup = window.popup.window.take();
    if let Some(popup) = popup {
        popup.close();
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

/// Shows the menu as soon as its page has content, so that it never flashes empty.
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

/// Right-aligned below the icon, but always inside the window.
fn bounds(window: &BrowserWindow, size: &Size) -> Option<Rect> {
    let anchor = window.popup.anchor.get()?;
    let window = window.native()?.client_area_bounds_in_screen();
    let x = tab::pixels(anchor.x + anchor.width) - size.width;
    let limit = (window.width - size.width).max(0);
    Some(Rect {
        x: window.x + x.clamp(0, limit),
        y: window.y + tab::pixels(anchor.y + anchor.height),
        width: size.width,
        height: size.height,
    })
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
            let is_current = window.is_some_and(|window| {
                let owner = state::with(|state| state.window(self.owner)).flatten();
                let popup = owner.and_then(|owner| owner.popup.window.borrow().clone());
                popup.is_some_and(|popup| popup.is_same(Some(&mut View::from(&*window))) != 0)
            });
            if active == 0 && is_current {
                post(Job::ClosePopup(self.owner));
            }
            post(Job::ReportWindow(self.owner));
        }
    }
}
