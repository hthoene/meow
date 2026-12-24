//! Right clicks on the parts of the interface that move the window.
//!
//! Chromium treats these parts like a title bar and keeps all clicks there from the page. Meow therefore looks
//! at the messages of the system before Chromium does, and tells the interface, which opens its menu.

#[cfg_attr(target_os = "linux", path = "title_bar/linux.rs")]
#[cfg_attr(target_os = "windows", path = "title_bar/windows.rs")]
mod system;

use std::{rc::Rc, sync::Arc};

use meow_core::{EngineEvent, Point, WindowEvent, WindowId};

#[cfg(target_os = "windows")]
pub(crate) use self::system::begin;
#[cfg(target_os = "linux")]
pub(crate) use self::system::{Regions, look_at};
use crate::{
    state::{self, Job, post},
    window::BrowserWindow,
};

/// The window that `is_meant`, if it has a tab bar. The others have no menu for such a place.
fn find(is_meant: impl Fn(&cef::Window) -> bool) -> Option<Rc<BrowserWindow>> {
    let windows = state::with(|state| state.windows_with_tabs())?;
    let mut windows = windows.into_iter();
    windows.find(|window| window.native().is_some_and(|native| is_meant(&native)))
}

/// Chromium is in the middle of something, so the core only hears of it afterwards.
fn report(window: WindowId, pointer: Point) {
    post(Job::Emit(Arc::new(move || EngineEvent::Window {
        window,
        event: WindowEvent::TitleBarClicked(pointer),
    })));
}
