//! Lets a window appear together with its first picture.
//!
//! X11 fills a window with a colour whenever it appears or grows. Chromium sets that one while it creates the
//! window, which is before it knows the theme, and has another one for the window inside that it draws to.
//! Without them, the window shows what was at its place until its content is drawn, for example the page of
//! the previous tab.
#![expect(unsafe_code, reason = "only Xlib can change a window of X11")]

use std::{
    ffi::{CStr, c_int, c_uint, c_ulong, c_void},
    mem::transmute_copy,
    ptr::null_mut,
    slice,
};

use cef::{ImplWindow, Window, get_xdisplay, sys::XDisplay};

type SetBackground = unsafe extern "C" fn(*mut XDisplay, c_ulong, c_ulong) -> c_int;
type QueryTree = unsafe extern "C" fn(
    *mut XDisplay,
    c_ulong,
    *mut c_ulong,
    *mut c_ulong,
    *mut *mut c_ulong,
    *mut c_uint,
) -> c_int;
type Free = unsafe extern "C" fn(*mut c_void) -> c_int;
pub(crate) type Synchronize = unsafe extern "C" fn(*mut XDisplay, c_int) -> c_int;

pub(crate) type ErrorHandler = unsafe extern "C" fn(*mut XDisplay, *mut c_void) -> c_int;
pub(crate) type SetErrorHandler =
    unsafe extern "C" fn(Option<ErrorHandler>) -> Option<ErrorHandler>;

/// The name of X11 for no picture at all.
const NONE: c_ulong = 0;

/// Has to happen each time before the window appears, because Chromium creates the inner one at any time.
pub(crate) fn leave_unfilled(window: &Window) {
    let display = get_xdisplay();
    if !display.is_null() {
        // SAFETY: the display is open, and only this thread uses it.
        unsafe { clear_backgrounds(display, window.window_handle()) };
    }
}

unsafe fn clear_backgrounds(display: *mut XDisplay, window: c_ulong) -> Option<()> {
    // SAFETY: these are the types of Xlib.
    let (set_background, query_tree, free, synchronize, set_error_handler) = unsafe {
        (
            function::<SetBackground>(c"XSetWindowBackgroundPixmap")?,
            function::<QueryTree>(c"XQueryTree")?,
            function::<Free>(c"XFree")?,
            function::<Synchronize>(c"XSync")?,
            function::<SetErrorHandler>(c"XSetErrorHandler")?,
        )
    };
    let (mut root, mut parent, mut children, mut count) = (0, 0, null_mut(), 0);
    // SAFETY: the caller vouches for the display. Xlib returns as many windows as it says, until they are
    // freed.
    unsafe {
        let previous = set_error_handler(Some(ignore_error));
        set_background(display, window, NONE);
        let is_known = query_tree(
            display,
            window,
            &raw mut root,
            &raw mut parent,
            &raw mut children,
            &raw mut count,
        );
        if is_known != 0 && !children.is_null() {
            for child in slice::from_raw_parts(children, count as usize) {
                set_background(display, *child, NONE);
            }
            free(children.cast());
        }
        // Chromium shows the window over another connection, which must not overtake this one.
        synchronize(display, 0);
        set_error_handler(previous);
    }
    Some(())
}

/// The inner window can be gone by now. Xlib would end the program because of that.
pub(crate) unsafe extern "C" fn ignore_error(
    _display: *mut XDisplay,
    _error: *mut c_void,
) -> c_int {
    0
}

/// A function of Xlib. Chromium brings the library, so it stays loaded.
pub(crate) unsafe fn function<T>(name: &CStr) -> Option<T> {
    // SAFETY: the name ends with a zero.
    let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    // SAFETY: the caller names the type of the function, which has the size of a pointer.
    (!found.is_null()).then(|| unsafe { transmute_copy(&found) })
}
