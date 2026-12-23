use cef::{ImplWindow, Rect, Window};

/// Other systems open the window maximized and know themselves where it returns to.
pub(super) fn maximize(window: &Window, _normal: &Rect) {
    window.maximize();
}

/// Other systems draw around the window, not over it.
pub(super) fn hidden_edge(_window: &Window) -> u32 {
    0
}
