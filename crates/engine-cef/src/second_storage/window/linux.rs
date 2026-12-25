#![expect(unsafe_code, reason = "only Xlib can change a window of X11")]

use std::{
    cell::Cell,
    ffi::{c_int, c_uint, c_ulong},
};

use cef::{BrowserHost, ImplBrowserHost, get_xdisplay, sys::XDisplay};

use crate::unfilled::{SetErrorHandler, Synchronize, function, ignore_error};

type RootWindow = unsafe extern "C" fn(*mut XDisplay) -> c_ulong;
type CreateWindow = unsafe extern "C" fn(
    *mut XDisplay,
    c_ulong,
    c_int,
    c_int,
    c_uint,
    c_uint,
    c_uint,
    c_ulong,
    c_ulong,
) -> c_ulong;
type Reparent = unsafe extern "C" fn(*mut XDisplay, c_ulong, c_ulong, c_int, c_int) -> c_int;

thread_local! {
    /// The window that never appears.
    static HIDDEN: Cell<c_ulong> = const { Cell::new(0) };
}

/// False without X11.
pub(crate) fn can_hide() -> bool {
    !get_xdisplay().is_null()
}

pub(crate) fn hide(browser: &BrowserHost) -> bool {
    let (display, window) = (get_xdisplay(), browser.window_handle());
    // SAFETY: the display is open, and only this thread uses it.
    !display.is_null() && window != 0 && unsafe { move_away(display, window) }.is_some()
}

unsafe fn move_away(display: *mut XDisplay, window: c_ulong) -> Option<()> {
    // SAFETY: these are the types of Xlib.
    let (root, create, reparent, synchronize, set_error_handler) = unsafe {
        (
            function::<RootWindow>(c"XDefaultRootWindow")?,
            function::<CreateWindow>(c"XCreateSimpleWindow")?,
            function::<Reparent>(c"XReparentWindow")?,
            function::<Synchronize>(c"XSync")?,
            function::<SetErrorHandler>(c"XSetErrorHandler")?,
        )
    };
    // SAFETY: the caller vouches for the display.
    unsafe {
        let previous = set_error_handler(Some(ignore_error));
        if HIDDEN.get() == 0 {
            HIDDEN.set(create(display, root(display), 0, 0, 1, 1, 0, 0, 0));
        }
        let is_moved = reparent(display, window, HIDDEN.get(), 0, 0) != 0;
        // Chromium shows the window over another connection, which must not overtake this one.
        synchronize(display, 0);
        set_error_handler(previous);
        (is_moved && HIDDEN.get() != 0).then_some(())
    }
}
