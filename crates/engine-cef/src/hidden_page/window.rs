//! The window around a hidden page.

use cef::{
    ImplPanel, ImplPanelDelegate, ImplViewDelegate, ImplWindow, ImplWindowDelegate, Rect,
    RuntimeStyle, View, Window, WindowDelegate, WrapWindowDelegate, rc::Rc as _,
    wrap_window_delegate,
};

use crate::state;

/// Where the page is laid out if nobody ever sees anything of it.
const HIDDEN: Rect = Rect {
    x: 0,
    y: 0,
    width: 640,
    height: 480,
};
/// Outside of every screen.
const OUT_OF_SIGHT: Rect = Rect {
    x: -30_000,
    y: -30_000,
    width: 1,
    height: 1,
};

wrap_window_delegate! {
    pub(super) struct HiddenWindow {
        number: u32,
        view: View,
        is_shown: bool,
    }

    impl ViewDelegate {}

    impl PanelDelegate {}

    impl WindowDelegate {
        fn window_runtime_style(&self) -> RuntimeStyle {
            // CEF blocks the pages in its own style.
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
            is_menu: Option<&mut i32>,
            can_activate_menu: Option<&mut i32>,
        ) -> Option<Window> {
            // Others would take the focus, and end at the edge of the window they belong to.
            if let (true, Some(is_menu), Some(can_activate)) =
                (self.is_shown, is_menu, can_activate_menu)
            {
                *is_menu = 1;
                *can_activate = 0;
            }
            state::with(|state| state.owner_of_call(self.number)?.native()).flatten()
        }

        /// Chromium shows its question about a removal in the middle of this area.
        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            if self.is_shown {
                return OUT_OF_SIGHT;
            }
            let area = state::with(|state| Some(state.owner_of_call(self.number)?.page_area()));
            area.flatten().unwrap_or(HIDDEN)
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            state::with(|state| state.keep_window_of_call(self.number, window));
            window.set_to_fill_layout();
            window.add_child_view(Some(&mut self.view.clone()));
            // Hidden windows get no layout on their own, and Chromium's question needs it.
            window.layout();
            if self.is_shown {
                window.show();
            }
        }
    }
}
