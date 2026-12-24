//! Moves tabs to other windows of Meow.

use std::{mem::replace, rc::Rc};

use cef::{Browser, ImplBrowser, ImplView, ImplWindow, Rect, Window};
use meow_core::{DragImage, Point, PointerSpot, TabId, TabMover, WindowId};

use super::{owner, pixels};
use crate::{CefEngine, drag_image, popup, state::State, window::BrowserWindow};

impl TabMover for CefEngine {
    fn can_move_tabs(&self) -> bool {
        owner::CAN_CHANGE
    }

    fn move_tab(&self, tab: TabId, window: WindowId) {
        if let Some(window) = self.state.window(window) {
            self.state.move_tab(tab, &window);
        }
    }

    fn locate(&self, window: WindowId, point: Point, windows: &[WindowId]) -> PointerSpot {
        self.state.locate(window, point, windows)
    }

    fn control_drag_image(&self, window: WindowId, action: DragImage) {
        self.with_window(window, |window| drag_image::control(window, action));
    }
}

impl State {
    fn move_tab(&self, id: TabId, target: &Rc<BrowserWindow>) {
        let (Some(window), Some(main)) = (self.tab_window(id), target.native()) else {
            return;
        };
        let previous = {
            let mut tabs = self.tabs.borrow_mut();
            let Some(tab) = tabs.iter_mut().find(|tab| tab.id == id) else {
                return;
            };
            replace(&mut tab.owner, Rc::clone(target))
        };
        if previous.active.get() == Some(id) {
            previous.active.set(None);
            // A card belongs to the window of the tab, see `popup`.
            popup::close(&previous);
        }
        self.move_interface_pages(id, &previous, target);
        window.hide();
        owner::change(&window, &main);
    }

    /// The tab itself can show one, and so does its find bar.
    fn move_interface_pages(&self, id: TabId, from: &BrowserWindow, to: &BrowserWindow) {
        let find_bar = self.find_bar(id).and_then(|bar| bar.browser());
        let own: Vec<_> = self.tab_browser(id).into_iter().chain(find_bar).collect();
        let is_own = |page: &mut Browser| {
            let number = page.identifier();
            own.iter().any(|own| own.identifier() == number)
        };
        let moved: Vec<_> = from
            .interface_pages
            .borrow_mut()
            .extract_if(.., is_own)
            .collect();
        to.interface_pages.borrow_mut().extend(moved);
    }

    fn locate(&self, from: WindowId, point: Point, windows: &[WindowId]) -> PointerSpot {
        let corner = self.window(from).and_then(|window| window.native());
        let corner = corner.map_or_default(|window| window.client_area_bounds_in_screen());
        let desktop = (corner.x + pixels(point.x), corner.y + pixels(point.y));
        let windows = windows.iter().filter_map(|id| self.window(*id));
        let mut visible = windows.filter_map(|window| {
            let area = visible_area(&window.native()?)?;
            contains(&area, desktop).then_some((window, area))
        });
        let interface = visible.next().and_then(|(window, area)| {
            let position = Point {
                x: f64::from(desktop.0 - area.x),
                y: f64::from(desktop.1 - area.y),
            };
            (!contains(&window.page_area(), desktop)).then_some((window.id, position))
        });
        PointerSpot { desktop, interface }
    }
}

fn visible_area(window: &Window) -> Option<Rect> {
    let is_visible = window.is_visible() != 0 && window.is_minimized() == 0;
    is_visible.then(|| window.client_area_bounds_in_screen())
}

fn contains(area: &Rect, (x, y): (i32, i32)) -> bool {
    (area.x..area.x + area.width).contains(&x) && (area.y..area.y + area.height).contains(&y)
}
