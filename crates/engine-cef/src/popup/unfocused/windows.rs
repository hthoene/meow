#![expect(unsafe_code, reason = "CEF activates every window that it shows")]

use cef::{ImplWindow, Window};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongW, SetWindowLongW, WS_EX_NOACTIVATE,
};

/// Whether the system never gives the focus to a window that refuses it.
pub(crate) const IS_CERTAIN: bool = true;
pub(crate) const DECISION_MILLISECONDS: i64 = 0;

/// Chromium respects this style of a window when it shows it.
pub(crate) fn refuse_focus(window: &Window, refuses: bool) {
    let handle = window.window_handle().0.cast();
    let refusal = WS_EX_NOACTIVATE.cast_signed();
    // SAFETY: the window exists as long as CEF returns it.
    let style = unsafe { GetWindowLongW(handle, GWL_EXSTYLE) };
    let style = if refuses {
        style | refusal
    } else {
        style & !refusal
    };
    // SAFETY: as above.
    unsafe { SetWindowLongW(handle, GWL_EXSTYLE, style) };
}
