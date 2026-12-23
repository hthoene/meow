use cef::{ImplWindow, Rect, Window};

/// Other systems open the window maximized and know themselves where it returns to.
pub(super) fn maximize(window: &Window, _normal: &Rect) {
    window.maximize();
}
