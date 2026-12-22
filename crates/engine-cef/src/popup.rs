//! The popup of an extension, in a small window below its icon.
//!
//! Extensions may exchange or remove their popup at any time, and only a page of the extension can
//! ask which one is set. The window therefore starts with the manifest, a page every extension has,
//! and moves on from there. Only then does it become visible.

use cef::{
    Browser, CefString, Frame, ImplBrowser, ImplBrowserHost, ImplFrame, ImplPanel,
    ImplPanelDelegate, ImplView, ImplViewDelegate, ImplWindow, ImplWindowDelegate, Rect,
    RuntimeStyle, Size, View, Window, WindowDelegate, WrapWindowDelegate, rc::Rc,
    window_create_top_level, wrap_window_delegate,
};
use meow_core::ExtensionId;

use crate::{
    client::{MeowClient, Role},
    state::{self, Job, State, post},
    tab,
    window::set_icon,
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

pub(crate) fn open(state: &State, extension: &ExtensionId, anchor: meow_core::Rect) {
    close(state);
    let address = format!("chrome-extension://{}{FIRST_PAGE}", extension.0);
    let mut client = MeowClient::new(Role::ExtensionPopup);
    if let Some(view) = tab::create_view(&mut client, &address, RuntimeStyle::ALLOY) {
        state.popup_anchor.set(Some(anchor));
        window_create_top_level(Some(&mut PopupWindow::new(View::from(&view))));
    }
}

pub(crate) fn close(state: &State) {
    state.click_observer.take();
    let popup = state.popup.take();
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

pub(crate) fn continue_loading(frame: &Frame) {
    let is_first = is_first_page(&CefString::from(&frame.url()).to_string());
    if is_first && frame.is_main() != 0 {
        frame.execute_java_script(Some(&CefString::from(OPEN_POPUP)), None, 0);
    } else if frame.is_main() != 0 {
        state::with(|state| state.popup_is_loaded.set(true));
        post(Job::ShowPopup);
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
pub(crate) fn resize(state: &State, size: &Size) {
    state.popup_size.set(Some((size.width, size.height)));
    let popup = state.popup.borrow().clone();
    if let (Some(popup), Some(bounds)) = (popup, bounds(state, size)) {
        popup.set_bounds(Some(&bounds));
    }
}

pub(crate) fn show(state: &State) {
    let popup = state.popup.borrow().clone();
    if let Some(popup) = popup.filter(|_| state.popup_is_loaded.get()) {
        popup.show();
        popup.activate();
    }
}

/// Right-aligned below the icon, but always inside the main window.
fn bounds(state: &State, size: &Size) -> Option<Rect> {
    let window = state.window()?.client_area_bounds_in_screen();
    let anchor = state.popup_anchor.get()?;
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
        view: View,
    }

    impl ViewDelegate {
        /// On Linux, windows that the user cannot resize only accept this size.
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            state::with(|state| state.popup_size.get())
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
            state::with(|state| state.window()).flatten()
        }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            state::with(|state| bounds(&state, &MIN_SIZE))
                .flatten()
                .unwrap_or_default()
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            state::with(|state| {
                state.popup_is_loaded.set(false);
                state.popup_size.set(None);
                state.popup.replace(Some(window.clone()));
            });
            window.set_to_fill_layout();
            set_icon(window);
            window.add_child_view(Some(&mut self.view.clone()));
        }

        fn on_window_activation_changed(&self, window: Option<&mut Window>, active: i32) {
            // An older popup may still report this while the next one opens.
            let is_current = window.is_some_and(|window| {
                let popup = state::with(|state| state.popup.borrow().clone()).flatten();
                popup.is_some_and(|popup| popup.is_same(Some(&mut View::from(&*window))) != 0)
            });
            if active == 0 && is_current {
                post(Job::ClosePopup);
            }
            post(Job::ReportWindow);
        }
    }
}
