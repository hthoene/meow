//! Maximizes a hidden window, which CEF cannot do without showing it at the wrong size.

use cef::{ImplWindow, Rect, Window, display_convert_screen_rect_to_pixels};
use tracing::warn;
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect},
    UI::WindowsAndMessaging::{SW_SHOWMAXIMIZED, SetWindowPlacement, WINDOWPLACEMENT},
};

/// Shows a window maximized that returns to `normal` later.
#[expect(unsafe_code, reason = "CEF knows no place for later")]
pub(super) fn maximize(window: &Window, normal: &Rect) {
    let normal = display_convert_screen_rect_to_pixels(Some(normal));
    let placement = WINDOWPLACEMENT {
        length: length_of::<WINDOWPLACEMENT>(),
        showCmd: SW_SHOWMAXIMIZED as u32,
        rcNormalPosition: in_work_area(RECT {
            left: normal.x,
            top: normal.y,
            right: normal.x + normal.width,
            bottom: normal.y + normal.height,
        }),
        ..WINDOWPLACEMENT::default()
    };
    let handle = window.window_handle().0.cast();
    // SAFETY: The window exists as long as CEF returns it, and the structure lives until the call returns.
    if unsafe { SetWindowPlacement(handle, &raw const placement) } == 0 {
        warn!("a window opens without being maximized");
    }
}

/// Windows tells versions of a structure apart by their length.
fn length_of<T>() -> u32 {
    u32::try_from(size_of::<T>()).unwrap_or_default()
}

/// Windows counts from the corner of the work area here, but from the corner of the screen elsewhere.
#[expect(unsafe_code, reason = "CEF does not know the difference")]
fn in_work_area(place: RECT) -> RECT {
    let mut monitor = MONITORINFO {
        cbSize: length_of::<MONITORINFO>(),
        ..MONITORINFO::default()
    };
    // SAFETY: Both structures live until the calls return, and the size of the second one is set.
    let is_known = unsafe {
        let screen = MonitorFromRect(&raw const place, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(screen, &raw mut monitor)
    };
    if is_known == 0 {
        return place;
    }
    let x = monitor.rcWork.left - monitor.rcMonitor.left;
    let y = monitor.rcWork.top - monitor.rcMonitor.top;
    RECT {
        left: place.left - x,
        top: place.top - y,
        right: place.right - x,
        bottom: place.bottom - y,
    }
}
