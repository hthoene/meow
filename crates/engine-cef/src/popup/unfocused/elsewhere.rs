use cef::Window;

use crate::canvas;

/// The system may give the focus to any window that appears.
pub(crate) const IS_CERTAIN: bool = false;

pub(crate) fn show(window: &Window) {
    canvas::show_above_page(window);
}
