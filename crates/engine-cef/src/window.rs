//! A window of Meow. Its main part shows the interface.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use cef::{
    Browser, ImplImage, ImplPanel, ImplPanelDelegate, ImplView, ImplViewDelegate, ImplWindow,
    ImplWindowDelegate, Point, Rect, RuntimeStyle, Size, View, Window, WindowDelegate,
    WrapWindowDelegate, image_create, rc::Rc as _, window_create_top_level, wrap_window_delegate,
};
use meow_core::{Insets, TabId, WindowContent, WindowEvent, WindowId};

use crate::{
    canvas, interface,
    popup::{self, Popup},
    profile::Profile,
    state::{self, Job, State, post},
    suggestions::{self, Suggestions},
};

const FIRST_SIZE: Size = Size {
    width: 1280,
    height: 800,
};
/// For the question which profile to use.
const CHOICE_SIZE: Size = Size {
    width: 480,
    height: 480,
};
const MIN_SIZE: Size = Size {
    width: 480,
    height: 320,
};

/// How far a new window is away from the previous one, so that both can be seen.
const CASCADE: i32 = 32;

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
}

impl BrowserWindow {
    pub(crate) fn new(id: WindowId, profile: Rc<Profile>, content: WindowContent) -> Self {
        Self {
            id,
            profile,
            content,
            window: RefCell::default(),
            interface: RefCell::default(),
            interface_pages: RefCell::default(),
            active: Cell::default(),
            insets: Cell::default(),
            popup: Popup::default(),
            suggestions: Suggestions::default(),
        }
    }

    /// The main window of the system.
    pub(crate) fn native(&self) -> Option<Window> {
        self.window.borrow().clone()
    }

    pub(crate) fn interface(&self) -> Option<View> {
        self.interface.borrow().clone()
    }

    pub(crate) fn focus_interface(&self) {
        if let (Some(window), Some(interface)) = (self.native(), self.interface()) {
            window.activate();
            interface.request_focus();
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
            canvas::show_window(&window);
        }
    }

    pub(crate) fn minimize(&self) {
        if let Some(window) = self.native() {
            window.minimize();
        }
    }

    fn first_size(&self) -> Size {
        match self.content {
            WindowContent::Browser => FIRST_SIZE,
            WindowContent::ProfileChoice => CHOICE_SIZE,
        }
    }

    fn fill(&self, state: &State, window: &Window) {
        window.center_window(Some(&self.first_size()));
        let previous = state.previous_window(self.id);
        if let Some(previous) = previous.filter(|previous| previous.is_maximized() == 0) {
            let Rect { x, y, .. } = previous.bounds();
            window.set_position(Some(&Point {
                x: x + CASCADE,
                y: y + CASCADE,
            }));
        }
        window.set_to_fill_layout();
        canvas::recolor_window(self, window);
        set_icon(window);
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

/// Gives a window the icon of Meow. Windows and macOS take it from the program instead.
pub(crate) fn set_icon(window: &Window) {
    if !cfg!(target_os = "linux") {
        return;
    }
    let load = |content| {
        let image = image_create()?;
        (image.add_png(1.0, Some(content)) != 0).then_some(image)
    };
    if let Some([small, large]) = state::with(|state| state.icon) {
        window.set_window_icon(load(small).as_mut());
        window.set_window_app_icon(load(large).as_mut());
    }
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

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            let window = state::with(|state| state.window(self.id)).flatten();
            let size = window.map_or(FIRST_SIZE, |window| window.first_size());
            Rect {
                x: 0,
                y: 0,
                width: size.width,
                height: size.height,
            }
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
                    suggestions::follow_window(&window);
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
