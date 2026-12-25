#![expect(unsafe_code, reason = "CEF cannot change the parent of a window")]

use std::{
    cell::Cell,
    ptr::{null, null_mut},
};

use cef::{BrowserHost, ImplBrowserHost};
use windows_sys::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            CreateWindowExW, GA_PARENT, GWL_STYLE, GetAncestor, GetWindowLongPtrW, SetParent,
            SetWindowLongPtrW, WINDOW_STYLE, WS_CHILD, WS_POPUP,
        },
    },
    w,
};

thread_local! {
    /// The window that never appears.
    static HIDDEN: Cell<HWND> = const { Cell::new(null_mut()) };
}

pub(crate) fn can_hide() -> bool {
    true
}

pub(crate) fn hide(browser: &BrowserHost) -> bool {
    let window: HWND = browser.window_handle().0.cast();
    if window.is_null() {
        return false;
    }
    // SAFETY: Chrome has just created the window on this thread, and the other one stays until the end.
    unsafe {
        if HIDDEN.get().is_null() {
            HIDDEN.set(create());
        }
        if HIDDEN.get().is_null() {
            return false;
        }
        // Windows insists on it before a window gets another one around it.
        let style = GetWindowLongPtrW(window, GWL_STYLE);
        let style = (style & !flag(WS_POPUP)) | flag(WS_CHILD);
        SetWindowLongPtrW(window, GWL_STYLE, style);
        SetParent(window, HIDDEN.get());
        GetAncestor(window, GA_PARENT) == HIDDEN.get()
    }
}

/// As a part of the style of a window, which Windows returns with a sign.
const fn flag(style: WINDOW_STYLE) -> isize {
    style.cast_signed() as isize
}

unsafe fn create() -> HWND {
    // SAFETY: the kind of window is one of the system.
    unsafe {
        CreateWindowExW(
            0,
            w!("STATIC"),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        )
    }
}
