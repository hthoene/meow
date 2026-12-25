//! Lets a card appear while the user goes on typing somewhere else.

#[cfg_attr(target_os = "linux", path = "unfocused/linux.rs")]
#[cfg_attr(target_os = "windows", path = "unfocused/windows.rs")]
#[cfg_attr(target_os = "macos", path = "unfocused/macos.rs")]
mod system;

use cef::{ImplWindow, Window};

pub(super) use self::system::IS_CERTAIN;
use crate::{
    canvas,
    state::{Job, post_delayed},
};

/// The system decides about the focus when the window appears. Afterwards, a click has to give it the focus.
pub(super) fn show(window: &Window) {
    system::refuse_focus(window, true);
    canvas::show_above_page(window);
    post_delayed(
        Job::AcceptFocus(window.clone()),
        system::DECISION_MILLISECONDS,
    );
}

pub(crate) fn accept_focus(window: &Window) {
    if window.is_closed() == 0 {
        system::refuse_focus(window, false);
    }
}
