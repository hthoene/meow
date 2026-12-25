#![expect(unsafe_code, reason = "only Xlib can change a window of X11")]

use std::ffi::{c_int, c_uint, c_ulong};

use cef::{get_xdisplay, sys::XDisplay};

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

/// Puts the window into one that never appears, so that it cannot appear either.
pub(super) fn hide(window: c_ulong, how: &str) {
    let display = get_xdisplay();
    if how == "none" || display.is_null() {
        return;
    }
    // SAFETY: the display is open, only this thread uses it, and these are the types of Xlib.
    unsafe {
        let (Some(root), Some(create), Some(reparent), Some(synchronize), Some(set_handler)) = (
            function::<RootWindow>(c"XDefaultRootWindow"),
            function::<CreateWindow>(c"XCreateSimpleWindow"),
            function::<Reparent>(c"XReparentWindow"),
            function::<Synchronize>(c"XSync"),
            function::<SetErrorHandler>(c"XSetErrorHandler"),
        ) else {
            return;
        };
        let previous = set_handler(Some(ignore_error));
        let parent = create(display, root(display), 0, 0, 1, 1, 0, 0, 0);
        reparent(display, window, parent, 0, 0);
        synchronize(display, 0);
        set_handler(previous);
    }
}
