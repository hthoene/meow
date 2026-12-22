//! The window of a tab.

use cef::{
    BrowserSettings, BrowserView, BrowserViewDelegate, CefString, ChromeToolbarType, Client,
    ImplBrowserViewDelegate, ImplPanel, ImplPanelDelegate, ImplViewDelegate, ImplWindowDelegate,
    Rect, RuntimeStyle, Size, View, Window, WindowDelegate, WrapBrowserViewDelegate,
    WrapWindowDelegate, browser_view_create, rc::Rc, window_create_top_level,
    wrap_browser_view_delegate, wrap_window_delegate,
};
use meow_core::TabId;
use tracing::error;

use crate::{
    client::{MeowClient, Role},
    state::{self, Job, post},
    window::set_icon,
};

/// A tab in the engine. The window is missing while it is created.
pub(crate) struct Tab {
    pub(crate) id: TabId,
    pub(crate) view: BrowserView,
    pub(crate) window: Option<Window>,
    pub(crate) title: String,
    /// The page, as long as it takes itself for visible although nobody saw it yet.
    pub(crate) never_shown: Option<String>,
}

/// CEF rounds coordinates to whole units, which are independent of the scale of the screen.
#[expect(
    clippy::cast_possible_truncation,
    reason = "positions in a window are small"
)]
pub(crate) fn pixels(length: f64) -> i32 {
    length.round() as i32
}

pub(crate) fn create_view(
    client: &mut Client,
    address: &str,
    style: RuntimeStyle,
) -> Option<BrowserView> {
    let view = browser_view_create(
        Some(client),
        Some(&CefString::from(address)),
        Some(&BrowserSettings::default()),
        None,
        None,
        Some(&mut TabView::new(style)),
    );
    if view.is_none() {
        error!("CEF did not create a view");
    }
    view
}

/// Creates the hidden window of a new tab.
pub(crate) fn open(id: TabId, address: &str) {
    let before = state::with(|state| state.pages()).unwrap_or_default();
    let mut client = MeowClient::new(Role::Tab(id));
    if let Some(view) = create_view(&mut client, address, RuntimeStyle::CHROME) {
        open_window(id, view);
        state::with(|state| state.expect_background(id, &before));
    }
}

fn open_window(id: TabId, view: BrowserView) {
    state::with(|state| {
        state.tabs.borrow_mut().push(Tab {
            id,
            view,
            window: None,
            title: String::new(),
            never_shown: None,
        });
    });
    window_create_top_level(Some(&mut TabWindow::new(id)));
}

wrap_browser_view_delegate! {
    struct TabView {
        style: RuntimeStyle,
    }

    impl ViewDelegate {}

    impl BrowserViewDelegate {
        fn browser_runtime_style(&self) -> RuntimeStyle {
            self.style
        }

        fn chrome_toolbar_type(&self, _view: Option<&mut BrowserView>) -> ChromeToolbarType {
            ChromeToolbarType::NONE
        }

        /// A page opened a new tab. Developer tools get a window of Chrome.
        fn on_popup_browser_view_created(
            &self,
            _view: Option<&mut BrowserView>,
            popup: Option<&mut BrowserView>,
            is_devtools: i32,
        ) -> i32 {
            let Some(popup) = popup.filter(|_| is_devtools == 0) else {
                return 0;
            };
            let expected = state::with(|state| state.take_expected_tab()).flatten();
            let Some(expected) = expected else { return 0 };
            open_window(expected.id, popup.clone());
            state::with(|state| state.emit(meow_core::EngineEvent::TabOpened(expected)));
            1
        }
    }
}

wrap_window_delegate! {
    struct TabWindow {
        id: TabId,
    }

    impl ViewDelegate {
        /// On Linux, windows that the user cannot resize only accept this size.
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            state::with(|state| state.tab_size(self.id)).unwrap_or_default()
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::CHROME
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
            state::with(|state| state.page_area()).unwrap_or_default()
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            let view = state::with(|state| state.set_tab_window(self.id, window)).flatten();
            window.set_to_fill_layout();
            set_icon(window);
            window.add_child_view(view.map(|view| View::from(&view)).as_mut());
        }

        fn on_window_activation_changed(&self, _window: Option<&mut Window>, _active: i32) {
            post(Job::ReportWindow);
        }

        /// Window managers may place the window on their own, for example after the full screen.
        fn on_window_bounds_changed(&self, _window: Option<&mut Window>, bounds: Option<&Rect>) {
            let is_misplaced = state::with(|state| state.is_misplaced(self.id, bounds));
            if is_misplaced == Some(true) {
                post(Job::Layout);
            }
        }

        /// A page entered or left the full screen.
        fn on_window_fullscreen_transition(
            &self,
            _window: Option<&mut Window>,
            is_completed: i32,
        ) {
            if is_completed != 0 {
                post(Job::Layout);
            }
        }
    }
}
