//! What X11 tells Chromium, so that Meow hears of clicks that Chromium keeps to itself, see `title_bar`.
#![expect(unsafe_code, reason = "called by Chromium in the place of libxcb")]

use std::{
    ffi::{CStr, c_void},
    ptr::null_mut,
    slice,
    sync::OnceLock,
};

use super::{Replacement, replacements};
use crate::{title_bar, unfilled::function};

pub(super) const REPLACEMENTS: &[Replacement] = replacements![
    c"xcb_poll_for_event": poll_for_event,
    c"xcb_poll_for_queued_event": poll_for_queued_event,
];

type Poll = unsafe extern "C" fn(*mut c_void) -> *mut u8;

/// Every message has this size, and libxcb adds four bytes.
const MESSAGE_BYTES: usize = 36;
/// The number of X11 for messages of extensions, which can be longer.
const OF_EXTENSION: u8 = 35;

unsafe extern "C" fn poll_for_event(connection: *mut c_void) -> *mut u8 {
    static THEIRS: OnceLock<Option<Poll>> = OnceLock::new();
    // SAFETY: Chromium passes what it wants to give to this function.
    unsafe { poll(&THEIRS, c"xcb_poll_for_event", connection) }
}

unsafe extern "C" fn poll_for_queued_event(connection: *mut c_void) -> *mut u8 {
    static THEIRS: OnceLock<Option<Poll>> = OnceLock::new();
    // SAFETY: Chromium passes what it wants to give to this function.
    unsafe { poll(&THEIRS, c"xcb_poll_for_queued_event", connection) }
}

/// # Safety
///
/// The function with this name has to be a [`Poll`] and take the connection.
unsafe fn poll(theirs: &OnceLock<Option<Poll>>, name: &CStr, connection: *mut c_void) -> *mut u8 {
    // SAFETY: The caller vouches for the type.
    let Some(theirs) = theirs.get_or_init(|| unsafe { function(name) }) else {
        return null_mut();
    };
    // SAFETY: The caller vouches for the connection.
    let message = unsafe { theirs(connection) };
    if !message.is_null() {
        // SAFETY: libxcb returned a whole message, which nobody else has yet.
        title_bar::look_at(unsafe { whole(message) });
    }
    message
}

/// # Safety
///
/// The message has to come from libxcb and stay until the result is gone.
unsafe fn whole<'a>(message: *const u8) -> &'a [u8] {
    // SAFETY: Every message is at least that long.
    let start = unsafe { slice::from_raw_parts(message, MESSAGE_BYTES) };
    let [kind, _, _, _, a, b, c, d, ..] = start else {
        return start;
    };
    if kind & 0x7f != OF_EXTENSION {
        return start;
    }
    // The rest is counted in units of four bytes.
    let more = u32::from_ne_bytes([*a, *b, *c, *d]) as usize * 4;
    // SAFETY: The message says how long it is.
    unsafe { slice::from_raw_parts(message, MESSAGE_BYTES + more) }
}
