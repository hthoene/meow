#![expect(unsafe_code, reason = "CEF does not tell about these messages")]

use std::{cell::Cell, ptr::null_mut};

use cef::{ImplDisplay, ImplWindow};
use meow_core::Point;
use tracing::warn;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
    Graphics::Gdi::ScreenToClient,
    System::Threading::GetCurrentThreadId,
    UI::WindowsAndMessaging::{
        CallNextHookEx, GA_ROOT, GetAncestor, HC_ACTION, HTCAPTION, MOUSEHOOKSTRUCT,
        SetWindowsHookExW, WH_MOUSE, WM_NCRBUTTONDBLCLK, WM_NCRBUTTONDOWN, WM_NCRBUTTONUP,
    },
};

use super::{find, report};

thread_local! {
    /// Whether the button went down on such a part.
    static IS_PRESSED: Cell<bool> = const { Cell::new(false) };
}

/// Looks at all messages of the mouse for this thread until it ends. They go to a window inside the one of
/// Meow, which Chromium replaces at any time.
pub(crate) fn begin() {
    // SAFETY: the function has the right type, and only this thread calls it.
    let hook =
        unsafe { SetWindowsHookExW(WH_MOUSE, Some(receive), null_mut(), GetCurrentThreadId()) };
    if hook.is_null() {
        warn!("right clicks beside the tabs have no menu");
    }
}

unsafe extern "system" fn receive(code: i32, message: WPARAM, details: LPARAM) -> LRESULT {
    if code == HC_ACTION.cast_signed() {
        // SAFETY: the system passes a description that is valid until this returns.
        let click = unsafe { &*(details as *const MOUSEHOOKSTRUCT) };
        if click.wHitTestCode == HTCAPTION && take(message, click) {
            return 1;
        }
    }
    // SAFETY: these are the values that the system passed.
    unsafe { CallNextHookEx(null_mut(), code, message, details) }
}

/// Returns whether the message is not for Chromium.
fn take(message: WPARAM, click: &MOUSEHOOKSTRUCT) -> bool {
    let is_press = match u32::try_from(message) {
        Ok(WM_NCRBUTTONDOWN | WM_NCRBUTTONDBLCLK) => true,
        Ok(WM_NCRBUTTONUP) => false,
        _ => return false,
    };
    // SAFETY: the call takes any window.
    let main = unsafe { GetAncestor(click.hwnd, GA_ROOT) };
    let Some(window) = find(|native| main == native.window_handle().0.cast()) else {
        return false;
    };
    if IS_PRESSED.replace(is_press) && !is_press {
        let display = window.native().and_then(|native| native.display());
        let scale = display.map_or(1.0, |display| f64::from(display.device_scale_factor()));
        if let Some(place) = inside(main, click.pt) {
            let pointer = Point {
                x: f64::from(place.x) / scale,
                y: f64::from(place.y) / scale,
            };
            report(window.id, pointer);
        }
    }
    true
}

/// The same place relative to the window.
fn inside(window: HWND, mut place: POINT) -> Option<POINT> {
    // SAFETY: the place is valid until the call returns.
    let is_known = unsafe { ScreenToClient(window, &raw mut place) } != 0;
    is_known.then_some(place)
}
