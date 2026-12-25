#![expect(
    unsafe_code,
    reason = "only Xlib can tell the window manager that a window wants no focus"
)]

use std::ffi::{c_int, c_long, c_ulong, c_void};

use cef::{ImplWindow, Window, get_xdisplay, sys::XDisplay};

use crate::unfilled::{Synchronize, function};

/// What a window tells the window manager. The rest of the structure stays as it is.
#[repr(C)]
struct Hints {
    flags: c_long,
    accepts_focus: c_int,
}

type GetHints = unsafe extern "C" fn(*mut XDisplay, c_ulong) -> *mut Hints;
type AllocateHints = unsafe extern "C" fn() -> *mut Hints;
type SetHints = unsafe extern "C" fn(*mut XDisplay, c_ulong, *mut Hints) -> c_int;
type Free = unsafe extern "C" fn(*mut c_void) -> c_int;

/// Whether the system never gives the focus to a window that refuses it. Not every window manager respects it.
pub(crate) const IS_CERTAIN: bool = false;
/// Window managers learn about a new window a moment later.
pub(crate) const DECISION_MILLISECONDS: i64 = 500;

/// Tells that `accepts_focus` is set.
const KNOWS_FOCUS: c_long = 1;

pub(crate) fn refuse_focus(window: &Window, refuses: bool) {
    let display = get_xdisplay();
    if !display.is_null() {
        // SAFETY: the display is open, and only this thread uses it.
        unsafe { change_hints(display, window.window_handle(), !refuses) };
    }
}

unsafe fn change_hints(display: *mut XDisplay, window: c_ulong, accepts_focus: bool) -> Option<()> {
    // SAFETY: these are the types of Xlib.
    let (get, allocate, set, free, synchronize) = unsafe {
        (
            function::<GetHints>(c"XGetWMHints")?,
            function::<AllocateHints>(c"XAllocWMHints")?,
            function::<SetHints>(c"XSetWMHints")?,
            function::<Free>(c"XFree")?,
            function::<Synchronize>(c"XSync")?,
        )
    };
    // SAFETY: the caller vouches for the display and the window. Xlib returns a complete structure or none, and
    // it belongs to this function until it is freed.
    unsafe {
        let known = get(display, window);
        let hints = if known.is_null() { allocate() } else { known };
        let fields = hints.as_mut()?;
        fields.flags |= KNOWS_FOCUS;
        fields.accepts_focus = accepts_focus.into();
        set(display, window, hints);
        free(hints.cast());
        // Chromium talks to the system over another connection, which must not overtake this one.
        synchronize(display, 0);
    }
    Some(())
}
