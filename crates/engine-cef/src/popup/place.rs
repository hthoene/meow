//! Where a popup appears and how large it may get.

use cef::{ImplDisplay, ImplWindow, Rect, Size, display_convert_screen_rect_to_pixels};

use crate::{tab, window::BrowserWindow};

/// The limits Chrome has for popups.
pub(crate) const MIN_SIZE: Size = Size {
    width: 25,
    height: 25,
};
pub(crate) const MAX_SIZE: Size = Size {
    width: 800,
    height: 600,
};

/// A menu below a button at the end of the screen is at least this high.
const MIN_MENU_HEIGHT: i32 = 200;

/// Where a popup appears, always inside the window.
#[derive(Clone, Copy)]
pub(crate) struct Place {
    pub(crate) button: meow_core::Rect,
    pub(crate) alignment: Alignment,
}

#[derive(Clone, Copy)]
pub(crate) enum Alignment {
    /// Below a button at the right side of the window, ending at the same edge.
    End,
    /// Below a button, starting at the same edge.
    Start,
    /// Like `Start`, or at the pointer. It moves up if there is no space below.
    Pointer,
}

/// Where a page of this size goes.
pub(crate) fn bounds(window: &BrowserWindow, size: &Size) -> Option<Rect> {
    let Place { button, alignment } = window.popup.place.get()?;
    let window = window.native()?.client_area_bounds_in_screen();
    let below = tab::pixels(button.y + button.height);
    let (x, y) = match alignment {
        Alignment::End => (tab::pixels(button.x + button.width) - size.width, below),
        Alignment::Start => (tab::pixels(button.x), below),
        Alignment::Pointer => {
            let limit = (window.height - size.height).max(0);
            (tab::pixels(button.x), below.min(limit))
        }
    };
    let limit = (window.width - size.width).max(0);
    Some(Rect {
        x: window.x + x.clamp(0, limit),
        y: window.y + y,
        width: size.width,
        height: size.height,
    })
}

/// How many pixels the window gets for a page of this size. Windows also rounds the place, which can add one.
pub(super) fn pixels_of_window(window: &BrowserWindow, size: &Size) -> Option<(i32, i32)> {
    if cfg!(target_os = "windows") {
        let pixels = display_convert_screen_rect_to_pixels(Some(&bounds(window, size)?));
        return Some((pixels.width, pixels.height));
    }
    let scale = f64::from(window.native()?.display()?.device_scale_factor());
    let pixels = |length| tab::pixels((f64::from(length) * scale).ceil());
    Some((pixels(size.width), pixels(size.height)))
}

/// How large a menu may get, which has to fit between its button and the end of the screen. The page scrolls
/// if that is not enough.
pub(crate) fn max_menu_size(window: &BrowserWindow) -> Size {
    space_below(window).unwrap_or(MAX_SIZE)
}

fn space_below(window: &BrowserWindow) -> Option<Size> {
    let Place { button, alignment } = window.popup.place.get()?;
    // It moves up instead.
    if matches!(alignment, Alignment::Pointer) {
        return Some(MAX_SIZE);
    }
    let window = window.native()?;
    let top = window.client_area_bounds_in_screen().y + tab::pixels(button.y + button.height);
    let screen = window.display()?.work_area();
    let space = screen.y + screen.height - top;
    Some(Size {
        width: MAX_SIZE.width,
        height: space.clamp(MIN_MENU_HEIGHT, MAX_SIZE.height),
    })
}
