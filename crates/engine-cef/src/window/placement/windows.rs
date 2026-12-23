//! What CEF does not know about the place of a window on Windows.

use cef::{ImplWindow, Rect, Window, display_convert_screen_rect_to_pixels};
use tracing::warn;
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::{
        Dwm::{DWMWA_VISIBLE_FRAME_BORDER_THICKNESS, DwmGetWindowAttribute},
        Gdi::{
            ClientToScreen, GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
            MonitorFromRect, MonitorFromWindow,
        },
    },
    UI::WindowsAndMessaging::{SW_SHOWMAXIMIZED, SetWindowPlacement, WINDOWPLACEMENT},
};

/// Shows a window maximized that returns to `normal` later. CEF cannot do that without showing it at the
/// wrong size.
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
    // SAFETY: The structure lives until the call returns.
    let screen = unsafe { MonitorFromRect(&raw const place, MONITOR_DEFAULTTONEAREST) };
    let Some(monitor) = describe(screen) else {
        return place;
    };
    let x = monitor.rcWork.left - monitor.rcMonitor.left;
    let y = monitor.rcWork.top - monitor.rcMonitor.top;
    RECT {
        left: place.left - x,
        top: place.top - y,
        right: place.right - x,
        bottom: place.bottom - y,
    }
}

#[expect(unsafe_code, reason = "CEF does not describe screens in pixels")]
fn describe(screen: HMONITOR) -> Option<MONITORINFO> {
    let mut monitor = MONITORINFO {
        cbSize: length_of::<MONITORINFO>(),
        ..MONITORINFO::default()
    };
    // SAFETY: The structure lives until the call returns, and its size is set.
    let is_known = unsafe { GetMonitorInfoW(screen, &raw mut monitor) } != 0;
    is_known.then_some(monitor)
}

/// Windows draws its line around a window over the outermost pixels. A maximized window has none, but
/// reaches beyond the screen instead.
pub(super) fn hidden_edge(window: &Window) -> u32 {
    let handle = window.window_handle().0.cast();
    if window.is_maximized() == 0 {
        line_width(handle)
    } else {
        beyond_screen(handle)
    }
}

/// Windows 10 does not know this question, and draws its line outside.
#[expect(unsafe_code, reason = "CEF does not know the line")]
fn line_width(window: HWND) -> u32 {
    let mut width = 0_u32;
    // SAFETY: The number lives until the call returns, and its length is the given one.
    let result = unsafe {
        DwmGetWindowAttribute(
            window,
            DWMWA_VISIBLE_FRAME_BORDER_THICKNESS as u32,
            (&raw mut width).cast(),
            length_of::<u32>(),
        )
    };
    if result < 0 { 0 } else { width }
}

#[expect(unsafe_code, reason = "CEF rounds to whole units of the interface")]
fn beyond_screen(window: HWND) -> u32 {
    let mut corner = POINT::default();
    // SAFETY: The structure lives until the call returns, and a window that is gone is only an error.
    let (is_known, screen) = unsafe {
        (
            ClientToScreen(window, &raw mut corner) != 0,
            MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
        )
    };
    describe(screen)
        .filter(|_| is_known)
        .and_then(|monitor| u32::try_from(monitor.rcWork.top - corner.y).ok())
        .unwrap_or_default()
}
