//! Shows a popup once its page fills it.

use cef::{ImplBrowser, ImplView, ImplWindow, Size, Window};

use super::{
    Kind,
    place::{MIN_SIZE, bounds, max_menu_size},
    report, unfocused, visible_tab,
};
use crate::{
    canvas,
    content_size::{self, ContentSize},
    first_paint,
    window::BrowserWindow,
};

/// Shows the popup as soon as its page has drawn the current content. It would flash empty otherwise.
pub(super) fn show_drawn(window: &BrowserWindow) {
    let popup = &window.popup;
    if !popup.is_loaded.get() || popup.is_shown.get() {
        return;
    }
    if let Some(frame) = popup.browser().and_then(|browser| browser.main_frame()) {
        popup.picture.set(popup.picture.get().wrapping_add(1));
        first_paint::ask(&frame, popup.picture.get());
    }
}

/// Makes a menu as large as its content.
pub(crate) fn fit(window: &BrowserWindow, content: ContentSize) {
    let size = content.window(&MIN_SIZE, &max_menu_size(window));
    resize_menu(window, &size);
    show_filled(window, &size);
}

pub(super) fn resize_menu(window: &BrowserWindow, size: &Size) {
    let frame = window
        .popup
        .browser()
        .and_then(|browser| browser.main_frame());
    let pixels = bounds(window, size).and_then(|bounds| content_size::pixels(window, &bounds));
    if let (Some(frame), Some(pixels)) = (frame, pixels) {
        content_size::tell(&frame, pixels, max_menu_size(window).height);
    }
    resize(window, size);
}

/// Follows the size of the page.
pub(crate) fn resize(window: &BrowserWindow, size: &Size) {
    window.popup.size.set(Some((size.width, size.height)));
    let popup = window.popup.window.borrow().clone();
    if let (Some(popup), Some(bounds)) = (popup, bounds(window, size)) {
        popup.set_bounds(Some(&bounds));
    }
    // The picture that is on its way has the old size.
    show_drawn(window);
}

/// Shows a menu or panel as soon as its page has content.
pub(crate) fn show_filled(window: &BrowserWindow, size: &Size) {
    if size.height > MIN_SIZE.height && !window.popup.is_loaded.replace(true) {
        show_drawn(window);
    }
}

pub(crate) fn show(window: &BrowserWindow, picture: i32) {
    let is_current = window.popup.is_loaded.get() && window.popup.picture.get() == picture;
    let popup = window.popup.window.borrow().clone();
    if let Some(popup) = popup.filter(|_| is_current) {
        window.popup.is_shown.set(true);
        if window.popup.kind.get() == (Kind::Card { takes_focus: false }) {
            let front = focused_window(window).filter(|_| !unfocused::IS_CERTAIN);
            window.popup.front.replace(front);
            unfocused::show(window, &popup);
        } else {
            canvas::show_above_page(&popup);
            take_focus(window, &popup);
        }
        report(window, true);
    }
}

pub(super) fn take_focus(window: &BrowserWindow, popup: &Window) {
    unfocused::accept_focus(window, popup);
    popup.activate();
    // A card that appeared without the focus has not given it to its page yet.
    let view = window.popup.view.borrow().clone();
    if let Some(view) = view {
        view.request_focus();
    }
}

/// The window of the visible tab or the main one, if the user is there.
fn focused_window(window: &BrowserWindow) -> Option<Window> {
    let mut windows = [visible_tab(window), window.native()].into_iter().flatten();
    windows.find(|window| window.is_active() != 0)
}
