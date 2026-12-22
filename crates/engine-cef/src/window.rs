//! The main window, which shows the interface.

use cef::{
    ImplImage, ImplPanel, ImplPanelDelegate, ImplViewDelegate, ImplWindow, ImplWindowDelegate,
    Rect, RuntimeStyle, Size, View, Window, WindowDelegate, WrapWindowDelegate, image_create,
    rc::Rc, window_create_top_level, wrap_window_delegate,
};
use meow_core::EngineEvent;

use crate::{
    interface,
    state::{self, Job, post},
};

const FIRST_SIZE: Size = Size {
    width: 1280,
    height: 800,
};
const MIN_SIZE: Size = Size {
    width: 480,
    height: 320,
};

/// Creates the hidden window together with the interface.
pub(crate) fn create() {
    window_create_top_level(Some(&mut MainWindow::new(FIRST_SIZE)));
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
        first_size: Size,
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
            Rect {
                x: 0,
                y: 0,
                width: self.first_size.width,
                height: self.first_size.height,
            }
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            window.center_window(Some(&self.first_size));
            window.set_to_fill_layout();
            set_icon(window);
            state::with(|state| state.set_window(window));
            let mut view = interface::create_view().map(|view| View::from(&view));
            window.add_child_view(view.as_mut());
            state::with(|state| state.set_interface(view));
        }

        fn on_window_bounds_changed(&self, _window: Option<&mut Window>, _bounds: Option<&Rect>) {
            state::with(|state| state.layout());
            post(Job::ClosePopup);
            post(Job::ReportWindow);
        }

        fn on_window_activation_changed(&self, _window: Option<&mut Window>, _active: i32) {
            post(Job::ReportWindow);
        }

        /// The tabs go first, because their pages may ask the user to stay.
        fn can_close(&self, _window: Option<&mut Window>) -> i32 {
            let can_close = state::with(|state| {
                let can_close = state.tabs.borrow().is_empty();
                if !can_close {
                    state.emit(EngineEvent::WindowCloseRequested);
                }
                can_close
            });
            can_close.unwrap_or(true).into()
        }

        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            state::with(|state| state.clear_window());
        }
    }
}
