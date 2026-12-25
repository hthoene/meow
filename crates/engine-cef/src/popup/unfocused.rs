//! Lets a card appear while the user goes on typing somewhere else.

#[cfg_attr(target_os = "linux", path = "unfocused/linux.rs")]
#[cfg_attr(target_os = "windows", path = "unfocused/windows.rs")]
#[cfg_attr(target_os = "macos", path = "unfocused/macos.rs")]
mod system;

use cef::{ImplView, ImplWindow, View, Window};
use meow_core::WindowId;

pub(super) use self::system::IS_CERTAIN;
use crate::{
    canvas,
    state::{Job, State, post_delayed},
    window::BrowserWindow,
};

/// The system decides about the focus when the window appears. Afterwards, a click has to give it the focus.
pub(super) fn show(owner: &BrowserWindow, popup: &Window) {
    system::refuse_focus(popup, true);
    canvas::show_above_page(popup);
    post_delayed(
        Job::AcceptFocus(owner.id, popup.clone()),
        system::DECISION_MILLISECONDS,
    );
}

/// Another popup may have taken the place of this one.
pub(super) fn accept_focus(owner: &BrowserWindow, popup: &Window) {
    let current = owner.popup.window.borrow().clone();
    let is_same = |current: &Window| current.is_same(Some(&mut View::from(popup))) != 0;
    if popup.is_closed() == 0 && current.as_ref().is_some_and(is_same) {
        system::refuse_focus(popup, false);
        // From now on, it only gets the focus if the user wants that.
        owner.popup.front.take();
    }
}

impl State {
    pub(crate) fn accept_focus(&self, owner: WindowId, popup: &Window) {
        if let Some(owner) = self.window(owner) {
            accept_focus(&owner, popup);
        }
    }
}
