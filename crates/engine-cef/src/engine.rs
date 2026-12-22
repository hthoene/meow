use std::rc::Rc;

use cef::{
    Browser, CefString, ColorVariant, ImplBrowser, ImplFrame, ImplRequestContext, ImplWindow,
    request_context_get_global_context,
};
use meow_core::{Engine, ExtensionId, Insets, Privacy, Rect, TabId};

use crate::{popup, privacy, state::State, tab};

/// Chromium, controlled through CEF.
#[expect(
    missing_debug_implementations,
    reason = "the state consists of objects of CEF"
)]
pub struct CefEngine {
    state: Rc<State>,
}

impl CefEngine {
    pub(crate) fn new(state: Rc<State>) -> Self {
        Self { state }
    }

    fn with_browser(&self, tab: TabId, action: impl FnOnce(&Browser)) {
        if let Some(browser) = self.state.tab_browser(tab) {
            action(&browser);
        }
    }
}

impl Engine for CefEngine {
    fn open_tab(&self, address: &str) -> TabId {
        let id = self.state.next_tab_id();
        tab::open(id, address);
        id
    }

    fn close_tab(&self, tab: TabId) {
        self.state.close_tab(tab);
    }

    fn show_tab(&self, tab: TabId) {
        self.state.show_tab(tab);
    }

    fn navigate(&self, tab: TabId, address: &str) {
        self.with_browser(tab, |browser| {
            if let Some(frame) = browser.main_frame() {
                frame.load_url(Some(&CefString::from(address)));
            }
        });
    }

    fn go_back(&self, tab: TabId) {
        self.with_browser(tab, ImplBrowser::go_back);
    }

    fn go_forward(&self, tab: TabId) {
        self.with_browser(tab, ImplBrowser::go_forward);
    }

    fn reload(&self, tab: TabId) {
        self.with_browser(tab, ImplBrowser::reload);
    }

    fn stop(&self, tab: TabId) {
        self.with_browser(tab, ImplBrowser::stop_load);
    }

    fn show_window(&self) {
        if let Some(window) = self.state.window() {
            window.show();
        }
    }

    fn minimize_window(&self) {
        if let Some(window) = self.state.window() {
            window.minimize();
        }
    }

    fn toggle_maximize_window(&self) {
        if let Some(window) = self.state.window() {
            if window.is_maximized() == 0 {
                window.maximize();
            } else {
                window.restore();
            }
        }
    }

    fn close_window(&self) {
        self.state.close_window();
    }

    fn set_page_insets(&self, insets: Insets) {
        self.state.set_insets(insets);
    }

    fn set_dark(&self, dark: bool) {
        let mode = if dark {
            ColorVariant::DARK
        } else {
            ColorVariant::LIGHT
        };
        if let Some(context) = request_context_get_global_context() {
            context.set_chrome_color_scheme(mode, 0);
        }
    }

    fn set_privacy(&self, privacy: &Privacy) {
        privacy::apply(privacy);
    }

    fn focus_interface(&self) {
        self.state.focus_interface();
    }

    fn send_to_interface(&self, message: &str) {
        self.state.send_to_interface(message);
    }

    fn open_extension_popup(&self, extension: &ExtensionId, anchor: Rect) {
        popup::open(&self.state, extension, anchor);
    }
}
