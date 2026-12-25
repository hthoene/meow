#![expect(unsafe_code, reason = "CEF activates every window that it shows")]

use cef::{ImplWindow, Window};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongW, SetWindowLongW, WS_EX_NOACTIVATE,
};

use crate::canvas;

pub(crate) const IS_CERTAIN: bool = true;

/// Chromium respects this style of a window when it shows it. Afterwards, a click has to activate the window
/// again.
pub(crate) fn show(window: &Window) {
    let handle = window.window_handle().0.cast();
    // SAFETY: the window exists as long as CEF returns it.
    let style = unsafe { GetWindowLongW(handle, GWL_EXSTYLE) };
    // SAFETY: as above.
    unsafe { SetWindowLongW(handle, GWL_EXSTYLE, style | WS_EX_NOACTIVATE.cast_signed()) };
    canvas::show_above_page(window);
    // SAFETY: as above.
    unsafe { SetWindowLongW(handle, GWL_EXSTYLE, style) };
}
