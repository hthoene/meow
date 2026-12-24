//! Windows with a page of the interface that lie above everything like a menu, but never get the keyboard focus.

use std::cell::{Cell, RefCell};

use cef::{
    BrowserView, ImplBrowser, ImplBrowserView, ImplPanel, ImplPanelDelegate, ImplView,
    ImplViewDelegate, ImplWindow, ImplWindowDelegate, Rect, RuntimeStyle, Size, View, Window,
    WindowDelegate, WrapWindowDelegate, rc::Rc, window_create_top_level, wrap_window_delegate,
};
use meow_core::WindowId;

use crate::{
    canvas,
    client::Role,
    content_size, state,
    tab::{self, pixels},
    window::BrowserWindow,
};

/// Before the page is visible, it only needs some size.
const FIRST_SIZE: Size = Size {
    width: 640,
    height: 320,
};

/// What such a window shows. A window of Meow has one of each kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Content {
    /// Of the address bar.
    Suggestions,
    /// The tab that follows the pointer.
    DragImage,
}

impl Content {
    fn page(self) -> &'static str {
        match self {
            Self::Suggestions => "meow://ui/suggestions.html",
            Self::DragImage => "meow://ui/drag-image.html",
        }
    }

    fn floating(self, window: &BrowserWindow) -> &Floating {
        match self {
            Self::Suggestions => &window.suggestions.floating,
            Self::DragImage => &window.drag_image,
        }
    }
}

#[derive(Default)]
pub(crate) struct Floating {
    window: RefCell<Option<Window>>,
    view: RefCell<Option<BrowserView>>,
    /// Relative to the window of Meow. None while nothing is visible.
    place: Cell<Option<(i32, i32, i32, i32)>>,
    /// The size that its page knows, for the line around it.
    pixels: Cell<Option<(i32, i32)>>,
}

impl Floating {
    pub(crate) fn window(&self) -> Option<Window> {
        self.window.borrow().clone()
    }

    pub(crate) fn hide(&self) {
        let was_visible = self.place.take().is_some();
        if let Some(window) = self.window().filter(|_| was_visible) {
            window.hide();
        }
    }

    pub(crate) fn close(&self) {
        self.place.take();
        self.pixels.take();
        self.view.take();
        let window = self.window.take();
        if let Some(window) = window {
            window.close();
        }
    }

    /// The window of Meow has another place now.
    pub(crate) fn follow_window(&self, owner: &BrowserWindow) {
        if let (Some(window), Some(bounds)) = (self.window(), self.bounds(owner)) {
            self.tell_size(owner, &bounds);
            window.set_bounds(Some(&bounds));
        }
    }

    fn tell_size(&self, owner: &BrowserWindow, bounds: &Rect) {
        let pixels = content_size::pixels(owner, bounds);
        let browser = self
            .view
            .borrow()
            .as_ref()
            .and_then(ImplBrowserView::browser);
        let frame = browser.and_then(|browser| browser.main_frame());
        if let (Some(frame), Some(size)) = (frame, pixels)
            && self.pixels.replace(pixels) != pixels
        {
            content_size::tell(&frame, size, bounds.height);
        }
    }

    fn bounds(&self, owner: &BrowserWindow) -> Option<Rect> {
        let (x, y, width, height) = self.place.get()?;
        let area = owner.native()?.client_area_bounds_in_screen();
        Some(Rect {
            x: area.x + x,
            y: area.y + y,
            width,
            height,
        })
    }
}

/// Loads the page unless it is there.
pub(crate) fn prepare(owner: &BrowserWindow, content: Content) {
    let floating = content.floating(owner);
    if floating.view.borrow().is_some() {
        return;
    }
    let role = Role::Floating(owner.id, content);
    let view = tab::create_view(&owner.profile, role, content.page(), RuntimeStyle::ALLOY);
    if let Some(view) = view {
        let mut window = FloatingWindow::new(owner.id, content, View::from(&view));
        floating.view.replace(Some(view));
        window_create_top_level(Some(&mut window));
    }
}

/// Shows it at this place in the window of Meow, or moves it there.
pub(crate) fn show(owner: &BrowserWindow, content: Content, place: &meow_core::Rect) {
    prepare(owner, content);
    let floating = content.floating(owner);
    let place = (
        pixels(place.x),
        pixels(place.y),
        pixels(place.width),
        pixels(place.height.ceil()),
    );
    let was_visible = floating.place.replace(Some(place)).is_some();
    floating.follow_window(owner);
    if let Some(window) = floating.window().filter(|_| !was_visible) {
        canvas::show_window(&window);
        // Without the focus, it appears where it was before, maybe behind the page. Chromium then puts it above
        // the page that it takes for the last one of this window, which can be in another one by now.
        if std::env::var_os("MEOW_TRY_OLD").is_none() { window.bring_to_top(); }
    }
}

wrap_window_delegate! {
    struct FloatingWindow {
        owner: WindowId,
        content: Content,
        view: View,
    }

    impl ViewDelegate {
        /// On Linux, windows that the user cannot resize only accept this size.
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            let place = state::with(|state| {
                let owner = state.window(self.owner)?;
                self.content.floating(&owner).place.get()
            });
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
                self.content.floating(&owner).window.replace(Some(window.clone()));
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
