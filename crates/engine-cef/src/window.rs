//! A window of Meow. Its main part shows the interface.

mod identity;
pub(crate) mod placement;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[cfg(target_os = "linux")]
use cef::LinuxWindowProperties;
use cef::{
    Browser, CefString, ImplPanel, ImplPanelDelegate, ImplView, ImplViewDelegate, ImplWindow,
    ImplWindowDelegate, Rect, RuntimeStyle, ShowState, Size, View, Window, WindowDelegate,
    WrapWindowDelegate, rc::Rc as _, window_create_top_level, wrap_window_delegate,
};
use meow_core::{Insets, TabId, WindowContent, WindowEvent, WindowId, WindowPlace};

use self::placement::Placement;

use crate::{
    canvas,
    floating::Floating,
    interface,
    popup::{self, Popup},
    profile::Profile,
    state::{self, Job, State, post},
    suggestions::Suggestions,
};

#[cfg(target_os = "linux")]
use crate::title_bar::Regions;

const MIN_SIZE: Size = Size {
    width: 480,
    height: 320,
};

pub(crate) struct BrowserWindow {
    pub(crate) id: WindowId,
    pub(crate) profile: Rc<Profile>,
    pub(crate) content: WindowContent,
    /// None until the system created it.
    window: RefCell<Option<Window>>,
    interface: RefCell<Option<View>>,
    /// Browsers that show a page of the interface.
    pub(crate) interface_pages: RefCell<Vec<Browser>>,
    pub(crate) active: Cell<Option<TabId>>,
    pub(crate) insets: Cell<Insets>,
    pub(crate) popup: Popup,
    pub(crate) suggestions: Suggestions,
    pub(crate) drag_image: Floating,
    pub(crate) placement: Placement,
    #[cfg(target_os = "linux")]
    pub(crate) title_bar: Regions,
}

impl BrowserWindow {
    pub(crate) fn new(
        id: WindowId,
        profile: Rc<Profile>,
        content: WindowContent,
        place: Option<WindowPlace>,
    ) -> Self {
        Self {
            id,
            profile,
            window: RefCell::default(),
            interface: RefCell::default(),
            interface_pages: RefCell::default(),
            active: Cell::default(),
            insets: Cell::default(),
            popup: Popup::default(),
            suggestions: Suggestions::default(),
            drag_image: Floating::default(),
            placement: Placement::new(&content, place),
            #[cfg(target_os = "linux")]
            title_bar: Regions::default(),
            content,
        }
    }

    /// The main window of the system.
    pub(crate) fn native(&self) -> Option<Window> {
        self.window.borrow().clone()
    }

    pub(crate) fn floating(&self) -> [&Floating; 2] {
        [&self.suggestions.floating, &self.drag_image]
    }

    pub(crate) fn interface(&self) -> Option<View> {
        self.interface.borrow().clone()
    }

    pub(crate) fn focus_interface(&self) {
        if let (Some(window), Some(interface)) = (self.native(), self.interface()) {
            if cfg!(target_os = "linux") && window.is_active() != 0 {
                // CEF gives the focus to the page of a new tab a moment later.
                post(Job::ActivateAgain(self.id));
            } else {
                window.activate();
            }
            interface.request_focus();
        }
    }

    /// X11 reports later that another window takes the focus. Until then, CEF does not activate this one,
    /// because it still seems to be active. Showing a visible window always activates it.
    pub(crate) fn activate_again(&self) {
        if let Some(window) = self.native().filter(|window| window.is_visible() != 0) {
            window.show();
        }
    }

    pub(crate) fn bring_to_front(&self) {
        if let Some(window) = self.native() {
            if window.is_minimized() != 0 {
                window.restore();
            }
            window.activate();
        }
    }

    pub(crate) fn toggle_maximized(&self) {
        if let Some(window) = self.native() {
            if window.is_maximized() == 0 {
                window.maximize();
            } else {
                window.restore();
            }
        }
    }

    /// Shows the window for the first time.
    pub(crate) fn show(&self) {
        if let Some(window) = self.native() {
            self.placement.show(&window);
        }
    }

    pub(crate) fn minimize(&self) {
        if let Some(window) = self.native() {
            window.minimize();
        }
    }

    fn fill(&self, state: &State, window: &Window) {
        self.placement
            .arrange(window, state.previous_window(self.id));
        window.set_to_fill_layout();
        canvas::recolor_window(self, window);
        self.identify(window);
        if let Some(app) = self.app() {
            window.set_title(Some(&CefString::from(app.title.as_str())));
        }
        self.window.replace(Some(window.clone()));
        let mut view = interface::create_view(self).map(|view| View::from(&view));
        window.add_child_view(view.as_mut());
        self.interface.replace(view);
    }
}

/// Creates the hidden native window. The interface follows with it.
pub(crate) fn create(id: WindowId) {
    window_create_top_level(Some(&mut MainWindow::new(id)));
}

wrap_window_delegate! {
    struct MainWindow {
        id: WindowId,
    }

    impl ViewDelegate {
        fn minimum_size(&self, _view: Option<&mut View>) -> Size {
            MIN_SIZE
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

        fn with_standard_window_buttons(&self, _window: Option<&mut Window>) -> i32 {
            // The buttons in the corner belong to the system there.
            cfg!(target_os = "macos").into()
        }

        fn can_resize(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn can_maximize(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        fn can_minimize(&self, _window: Option<&mut Window>) -> i32 {
            1
        }

        #[cfg(target_os = "linux")]
        fn linux_window_properties(
            &self,
            _window: Option<&mut Window>,
            properties: Option<&mut LinuxWindowProperties>,
        ) -> i32 {
            let window = state::with(|state| state.window(self.id)).flatten();
            let described = window.zip(properties);
            described.is_some_and(|(window, properties)| window.describe(properties)).into()
        }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            let window = state::with(|state| state.window(self.id)).flatten();
            window.map_or_default(|window| window.placement.first_bounds())
        }

        fn initial_show_state(&self, _window: Option<&mut Window>) -> ShowState {
            let window = state::with(|state| state.window(self.id)).flatten();
            window.map_or_default(|window| window.placement.first_state())
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            state::with(|state| {
                if let Some(known) = state.window(self.id) {
                    known.fill(&state, window);
                }
            });
        }

        fn on_theme_colors_changed(&self, window: Option<&mut Window>, _is_chrome_theme: i32) {
            let owner = state::with(|state| state.window(self.id)).flatten();
            if let (Some(owner), Some(window)) = (owner, window) {
                canvas::color_window(&owner, window);
            }
        }

        fn on_window_bounds_changed(&self, _window: Option<&mut Window>, _bounds: Option<&Rect>) {
            state::with(|state| {
                if let Some(window) = state.window(self.id) {
                    state.layout(&window);
                    popup::follow_window(&window);
                    for floating in window.floating() {
                        floating.follow_window(&window);
                    }
                }
            });
            post(Job::ReportWindow(self.id));
        }

        fn on_window_activation_changed(&self, _window: Option<&mut Window>, _active: i32) {
            post(Job::ReportWindow(self.id));
        }

        /// The tabs go first, because their pages may ask the user to stay.
        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            let can_close = state::with(|state| {
                let can_close = state.tabs_of(self.id).is_empty();
                if !can_close {
                    state.emit_for_window(self.id, WindowEvent::CloseRequested);
                }
                can_close
            });
            can_close.unwrap_or(true).into()
        }

        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            state::with(|state| state.forget_window(self.id));
        }
    }
}
