//! Where a window opens, and where it is afterwards.

#[cfg_attr(target_os = "windows", path = "placement/windows.rs")]
#[cfg_attr(not(target_os = "windows"), path = "placement/elsewhere.rs")]
mod system;

use std::cell::{Cell, RefCell};

use cef::{
    Display, ImplDisplay, ImplView, ImplWindow, Point, Rect, ShowState, Size, Window,
    display_get_alls, display_get_count, display_get_primary,
};
use meow_core::{Area, WindowContent, WindowPlace};

use crate::canvas;

const FIRST_SIZE: Size = Size {
    width: 1280,
    height: 800,
};
/// For the question which profile to use.
const CHOICE_SIZE: Size = Size {
    width: 480,
    height: 480,
};

/// How far a new window is away from the previous one, so that both can be seen.
const CASCADE: i32 = 32;

/// On Windows, a hidden window appears as soon as it is maximized, long before the interface is drawn.
/// It covers the whole screen from the beginning instead, and is maximized once it is shown.
const SHOWS_MAXIMIZED: bool = cfg!(target_os = "windows");

pub(crate) struct Placement {
    size: Size,
    /// Where the window returns to, as it was stored.
    first: Option<WindowPlace>,
    /// Where it is while it is not maximized, and where it was before that.
    normal: Cell<[Option<Area>; 2]>,
    reported: RefCell<Option<WindowPlace>>,
}

impl Placement {
    pub(super) fn new(content: &WindowContent, place: Option<WindowPlace>) -> Self {
        let size = match content {
            WindowContent::Browser | WindowContent::App(_) => FIRST_SIZE,
            WindowContent::ProfileChoice => CHOICE_SIZE,
        };
        let normal = place.as_ref().map(|place| place.on(&screens()));
        Self {
            size,
            first: place,
            normal: Cell::new([normal; 2]),
            reported: RefCell::default(),
        }
    }

    fn returns_maximized(&self) -> bool {
        self.first.as_ref().is_some_and(|place| place.maximized)
    }

    pub(super) fn first_bounds(&self) -> Rect {
        let [normal, _] = self.normal.get();
        let area = normal.map(|area| {
            if self.returns_maximized() && SHOWS_MAXIMIZED {
                WindowPlace::screen_of(area, &screens())
            } else {
                area
            }
        });
        let size = &self.size;
        area.map_or(
            Rect {
                x: 0,
                y: 0,
                width: size.width,
                height: size.height,
            },
            rect,
        )
    }

    pub(super) fn first_state(&self) -> ShowState {
        if self.returns_maximized() && !SHOWS_MAXIMIZED {
            ShowState::MAXIMIZED
        } else {
            ShowState::NORMAL
        }
    }

    /// Finds a place for a new window that does not return to an old one.
    pub(super) fn arrange(&self, window: &Window, previous: Option<Window>) {
        if self.first.is_some() {
            return;
        }
        window.center_window(Some(&self.size));
        if let Some(previous) = previous.filter(|previous| previous.is_maximized() == 0) {
            let previous = area(&previous.bounds());
            let next = Area {
                x: previous.x + CASCADE,
                y: previous.y + CASCADE,
                ..area(&window.bounds())
            };
            let next = next.inside(WindowPlace::screen_of(previous, &screens()));
            window.set_position(Some(&Point {
                x: next.x,
                y: next.y,
            }));
        }
    }

    pub(super) fn show(&self, window: &Window) {
        if let [Some(normal), _] = self.normal.get()
            && self.returns_maximized()
            && SHOWS_MAXIMIZED
        {
            system::maximize(window, &rect(normal));
        }
        canvas::show_window(window);
    }

    /// The place of the window if the user changed it since the last call.
    pub(crate) fn changed(&self, window: &Window) -> Option<WindowPlace> {
        let is_elsewhere = window.is_minimized() != 0 || window.is_fullscreen() != 0;
        if window.is_visible() == 0 || is_elsewhere {
            return None;
        }
        let now = area(&window.bounds());
        let [normal, before] = self.normal.get();
        let place = if window.is_maximized() == 0 {
            if normal != Some(now) {
                self.normal.set([Some(now), normal]);
            }
            WindowPlace {
                area: now,
                maximized: false,
                screens: screens(),
            }
        } else {
            // Some systems tell the new size first, and only then that the window is maximized.
            let normal = if normal == Some(now) { before } else { normal };
            self.normal.set([normal; 2]);
            let normal = normal.unwrap_or_else(|| self.centered(now));
            WindowPlace::maximized(normal, now, screens())
        };
        let mut reported = self.reported.borrow_mut();
        if reported.as_ref() == Some(&place) {
            return None;
        }
        reported.replace(place.clone());
        Some(place)
    }

    /// For a window that was maximized before anyone knew its place.
    fn centered(&self, screen: Area) -> Area {
        let Size { width, height } = self.size;
        Area {
            x: screen.x + (screen.width - width) / 2,
            y: screen.y + (screen.height - height) / 2,
            width,
            height,
        }
        .inside(screen)
    }
}

/// How many pixels of the screen the system hides at each edge of a window.
pub(crate) fn hidden_edge(window: &Window) -> u32 {
    if window.is_fullscreen() == 0 {
        system::hidden_edge(window)
    } else {
        0
    }
}

/// What windows can use of each screen, the main one first.
fn screens() -> Vec<Area> {
    let main = display_get_primary();
    let main_id = main.as_ref().map(Display::id);
    let mut all = vec![None; display_get_count()];
    display_get_alls(Some(&mut all));
    let others = all.into_iter().flatten();
    let others = others.filter(|display| Some(display.id()) != main_id);
    let all = main.into_iter().chain(others);
    all.map(|display| area(&display.work_area())).collect()
}

fn area(rect: &Rect) -> Area {
    Area {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
    }
}

fn rect(area: Area) -> Rect {
    Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height,
    }
}
