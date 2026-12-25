#![expect(unsafe_code, reason = "CEF cannot change the parent of a window")]

use std::ptr::null;

use cef::sys::HWND;
use windows_sys::{
    Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, GWL_STYLE, GetWindowLongPtrW, HWND_MESSAGE, SetParent, SetWindowLongPtrW,
        WS_CHILD, WS_POPUP,
    },
    w,
};

/// Puts the window into one that never appears, so that it cannot appear either.
pub(super) fn hide(window: HWND, how: &str) {
    let window = window.0.cast();
    // SAFETY: Chrome has just created the window on this thread.
    unsafe {
        let parent = match how {
            "none" => return,
            "message" => HWND_MESSAGE,
            _ => CreateWindowExW(
                0,
                w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                null(),
            ),
        };
        if how != "message" {
            let style = GetWindowLongPtrW(window, GWL_STYLE);
            let style = (style & !(WS_POPUP as isize)) | WS_CHILD as isize;
            SetWindowLongPtrW(window, GWL_STYLE, style);
        }
        SetParent(window, parent);
    }
}
