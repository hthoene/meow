//! The window with what the address bar suggests. It lies above the page like a menu, but the keyboard stays
//! in the address bar. Its page is there from the first letter until some time after the last one, so that
//! the list appears at once.

use std::cell::{Cell, RefCell};

use cef::{
    BrowserView, ImplPanel, ImplPanelDelegate, ImplView, ImplViewDelegate, ImplWindow,
    ImplWindowDelegate, Rect, RuntimeStyle, Size, View, Window, WindowDelegate, WrapWindowDelegate,
    rc::Rc, window_create_top_level, wrap_window_delegate,
};
use meow_core::{SuggestionWindow, WindowId};

use crate::{
    canvas,
    client::Role,
    state::{self, Job, post_delayed},
    tab::{self, pixels},
    window::BrowserWindow,
};

const PAGE: &str = "meow://ui/suggestions.html";
/// Between the address bar and the list.
const GAP: i32 = 4;
/// Before the first list, the page only needs some size.
const FIRST_SIZE: Size = Size {
    width: 640,
    height: 320,
};
/// How long the page waits for the next letter before it frees its memory.
const PATIENCE_MILLISECONDS: i64 = 60_000;

/// The suggestions of a window of Meow.
#[derive(Default)]
pub(crate) struct Suggestions {
    window: RefCell<Option<Window>>,
    view: RefCell<Option<BrowserView>>,
    /// Relative to the window of Meow. None while nothing is visible.
    place: Cell<Option<(i32, i32, i32, i32)>>,
    /// How often the list was needed.
    use_count: Cell<u32>,
}

pub(crate) fn control(window: &BrowserWindow, action: SuggestionWindow) {
    match action {
        SuggestionWindow::Prepare => {
            prepare(window);
            // Maybe nothing else follows.
            release_later(window);
        }
        SuggestionWindow::Show { place, height } => {
            prepare(window);
            let place = (
                pixels(place.x),
                pixels(place.y + place.height) + GAP,
                pixels(place.width),
                pixels(height.ceil()),
            );
            let was_visible = window.suggestions.place.replace(Some(place)).is_some();
            follow_window(window);
            let list = window.suggestions.window.borrow().clone();
            if let Some(list) = list.filter(|_| !was_visible) {
                canvas::show_window(&list);
            }
        }
        SuggestionWindow::Hide => hide(window),
    }
}

fn prepare(window: &BrowserWindow) {
    let suggestions = &window.suggestions;
    suggestions.use_count.set(suggestions.use_count.get() + 1);
    if suggestions.view.borrow().is_some() {
        return;
    }
    let role = Role::Suggestions(window.id);
    let view = tab::create_view(&window.profile, role, PAGE, RuntimeStyle::ALLOY);
    if let Some(view) = view {
        let mut list = ListWindow::new(window.id, View::from(&view));
        suggestions.view.replace(Some(view));
        window_create_top_level(Some(&mut list));
    }
}

fn hide(window: &BrowserWindow) {
    let suggestions = &window.suggestions;
    let list = suggestions.window.borrow().clone();
    if let Some(list) = list.filter(|_| suggestions.place.take().is_some()) {
        list.hide();
    }
    release_later(window);
}

fn release_later(window: &BrowserWindow) {
    let job = Job::ReleaseSuggestions(window.id, window.suggestions.use_count.get());
    post_delayed(job, PATIENCE_MILLISECONDS);
}

/// Frees the memory unless the list was needed again since then.
pub(crate) fn release(window: &BrowserWindow, use_count: u32) {
    if window.suggestions.use_count.get() == use_count {
        close(window);
    }
}

pub(crate) fn close(window: &BrowserWindow) {
    let suggestions = &window.suggestions;
    suggestions.place.take();
    suggestions.view.take();
    let list = suggestions.window.take();
    if let Some(list) = list {
        list.close();
    }
}

impl Suggestions {
    pub(crate) fn window(&self) -> Option<Window> {
        self.window.borrow().clone()
    }
}

/// The window of Meow has another place now.
pub(crate) fn follow_window(window: &BrowserWindow) {
    let list = window.suggestions.window.borrow().clone();
    if let (Some(list), Some(bounds)) = (list, bounds(window)) {
        list.set_bounds(Some(&bounds));
    }
}

fn bounds(window: &BrowserWindow) -> Option<Rect> {
    let (x, y, width, height) = window.suggestions.place.get()?;
    let area = window.native()?.client_area_bounds_in_screen();
    Some(Rect {
        x: area.x + x,
        y: area.y + y,
        width,
        height,
    })
}

wrap_window_delegate! {
    struct ListWindow {
        owner: WindowId,
        view: View,
    }

    impl ViewDelegate {
        /// On Linux, windows that the user cannot resize only accept this size.
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            let place = state::with(|state| state.window(self.owner)?.suggestions.place.get());
            place.flatten().map_or(FIRST_SIZE, |(_, _, width, height)| Size { width, height })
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
            is_menu: Option<&mut i32>,
            can_activate_menu: Option<&mut i32>,
        ) -> Option<Window> {
            // Only menus can stay without the focus.
            if let (Some(is_menu), Some(can_activate)) = (is_menu, can_activate_menu) {
                *is_menu = 1;
                *can_activate = 0;
            }
            state::with(|state| state.window(self.owner)?.native()).flatten()
        }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            Rect {
                x: 0,
                y: 0,
                width: FIRST_SIZE.width,
                height: FIRST_SIZE.height,
            }
        }

        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(window) = window else { return };
            if let Some(owner) = state::with(|state| state.window(self.owner)).flatten() {
                owner.suggestions.window.replace(Some(window.clone()));
                canvas::recolor_window(&owner, window);
            }
            window.set_to_fill_layout();
            window.add_child_view(Some(&mut self.view.clone()));
            // Hidden windows get no layout on their own, and the page measures its content.
            window.layout();
        }

        fn on_theme_colors_changed(&self, window: Option<&mut Window>, _is_chrome_theme: i32) {
            let owner = state::with(|state| state.window(self.owner)).flatten();
            if let (Some(owner), Some(window)) = (owner, window) {
                canvas::color_window(&owner, window);
            }
        }
    }
}
