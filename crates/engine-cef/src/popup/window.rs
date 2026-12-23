//! The system window of a popup.

use std::time::{SystemTime, UNIX_EPOCH};

use cef::{
    ImplPanel, ImplPanelDelegate, ImplView, ImplViewDelegate, ImplWindowDelegate, Rect,
    RuntimeStyle, Size, View, Window, WindowDelegate, WrapWindowDelegate, rc::Rc,
    wrap_window_delegate,
};
use meow_core::WindowId;

use super::{
    Kind,
    place::{MIN_SIZE, bounds},
    visible_tab,
};
use crate::{
    canvas,
    state::{self, Job, post},
    window::set_icon,
};

/// The clock of the interface.
fn milliseconds_since_1970() -> f64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    elapsed.unwrap_or_default().as_secs_f64() * 1000.0
}

wrap_window_delegate! {
    pub(super) struct PopupWindow {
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
            let owner = state::with(|state| state.window(self.owner)).flatten()?;
            // Otherwise a click on the page would bring its window to the front of the card.
            let tab = visible_tab(&owner).filter(|_| owner.popup.kind.get() != Kind::Menu);
            tab.or_else(|| owner.native())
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
                owner.popup.is_shown.set(false);
                owner.popup.size.set(None);
                owner.popup.window.replace(Some(window.clone()));
                canvas::recolor_window(&owner, window);
            }
            window.set_to_fill_layout();
            set_icon(window);
            window.add_child_view(Some(&mut self.view.clone()));
        }

        fn on_theme_colors_changed(&self, window: Option<&mut Window>, _is_chrome_theme: i32) {
            let owner = state::with(|state| state.window(self.owner)).flatten();
            if let (Some(owner), Some(window)) = (owner, window) {
                canvas::color_window(&owner, window);
            }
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
            if let Some(owner) = &current
                && active != 0
                && let Some(front) = owner.popup.front.take()
            {
                post(Job::Activate(front));
            }
            if let Some(owner) = current.filter(|_| active == 0) {
                owner.popup.lost_focus_at.set(Some(milliseconds_since_1970()));
                if owner.popup.kind.get() == Kind::Menu {
                    post(Job::ClosePopup(self.owner));
                }
            }
            post(Job::ReportWindow(self.owner));
        }
    }
}
