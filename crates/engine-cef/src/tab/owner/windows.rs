#![expect(unsafe_code, reason = "CEF cannot change the owner of a window")]

use cef::{ImplWindow, Window};
use windows_sys::Win32::UI::WindowsAndMessaging::{GWLP_HWNDPARENT, SetWindowLongPtrW};

pub(crate) const CAN_CHANGE: bool = true;
pub(crate) const IS_UNKNOWN_TO_CEF: bool = false;

/// Chromium asks the system for the owner whenever it needs it.
pub(crate) fn change(window: &Window, owner: &Window) {
    let handle = window.window_handle().0.cast();
    let owner = owner.window_handle().0 as isize;
    // SAFETY: both windows exist as long as CEF returns them.
    unsafe { SetWindowLongPtrW(handle, GWLP_HWNDPARENT, owner) };
}
