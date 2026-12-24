#![expect(unsafe_code, reason = "only Xlib can change a window of X11")]

use std::ffi::{CStr, c_char, c_int, c_uchar, c_ulong};

use cef::{ImplWindow, Window, get_xdisplay, sys::XDisplay};

use crate::unfilled::{SetErrorHandler, Synchronize, function, ignore_error};

type InternAtom = unsafe extern "C" fn(*mut XDisplay, *const c_char, c_int) -> c_ulong;
type SetTransientFor = unsafe extern "C" fn(*mut XDisplay, c_ulong, c_ulong) -> c_int;
type ChangeProperty = unsafe extern "C" fn(
    *mut XDisplay,
    c_ulong,
    c_ulong,
    c_ulong,
    c_int,
    c_int,
    *const c_uchar,
    c_int,
) -> c_int;

/// The number of X11 for a property that is a name.
const ATOM: c_ulong = 4;
const REPLACE: c_int = 0;

pub(crate) const CAN_CHANGE: bool = true;
/// Chromium closes a window together with the one that it was created for, even if that is another one now.
pub(crate) const IS_UNKNOWN_TO_CEF: bool = true;

pub(crate) fn change(window: &Window, owner: &Window) {
    let display = get_xdisplay();
    if !display.is_null() {
        // SAFETY: the display is open, and only this thread uses it.
        unsafe { set_owner(display, window.window_handle(), owner.window_handle()) };
    }
}

unsafe fn set_owner(display: *mut XDisplay, window: c_ulong, owner: c_ulong) -> Option<()> {
    // SAFETY: these are the types of Xlib.
    let (intern, set_transient_for, change_property, synchronize, set_error_handler) = unsafe {
        (
            function::<InternAtom>(c"XInternAtom")?,
            function::<SetTransientFor>(c"XSetTransientForHint")?,
            function::<ChangeProperty>(c"XChangeProperty")?,
            function::<Synchronize>(c"XSync")?,
            function::<SetErrorHandler>(c"XSetErrorHandler")?,
        )
    };
    // SAFETY: the caller vouches for the display, and the property is as long as it says.
    unsafe {
        let previous = set_error_handler(Some(ignore_error));
        let name = |name: &CStr| intern(display, name.as_ptr(), 0);
        // Chromium gives this kind to windows that belong to another one. Window managers do not add them to
        // the task bar.
        let kind = name(c"_NET_WM_WINDOW_TYPE_DIALOG");
        change_property(
            display,
            window,
            name(c"_NET_WM_WINDOW_TYPE"),
            ATOM,
            32,
            REPLACE,
            (&raw const kind).cast(),
            1,
        );
        set_transient_for(display, window, owner);
        // Chromium shows the window over another connection, which must not overtake this one.
        synchronize(display, 0);
        set_error_handler(previous);
    }
    Some(())
}
