use std::{cell::RefCell, ffi::c_ulong};

use cef::{DraggableRegion, ImplDisplay, ImplWindow, Rect};
use meow_core::Point;

use super::{find, report};

/// The number of X11 for a message of an extension, without the mark for those that programs send.
const OF_EXTENSION: u8 = 35;
const SENT: u8 = 0x80;
/// A press in version 2 of the extension for input. The others that Chromium uses have no such number.
const PRESS: u16 = 4;
const RIGHT: u32 = 3;
/// Up to the last field that matters here.
const PRESS_BYTES: usize = 58;

/// The parts of a window that move it, and those above them that do not.
#[derive(Default)]
pub(crate) struct Regions(RefCell<Vec<DraggableRegion>>);

impl Regions {
    pub(crate) fn keep(&self, regions: &[DraggableRegion]) {
        self.0.replace(regions.to_vec());
    }

    /// Later regions lie above the earlier ones.
    fn contains(&self, x: f64, y: f64) -> bool {
        let regions = self.0.borrow();
        let mut regions = regions.iter().rev();
        let region = regions.find(|region| contains(&region.bounds, x, y));
        region.is_some_and(|region| region.draggable != 0)
    }
}

fn contains(area: &Rect, x: f64, y: f64) -> bool {
    let is_in = |start: i32, length: i32, value: f64| {
        (f64::from(start)..f64::from(start) + f64::from(length)).contains(&value)
    };
    is_in(area.x, area.width, x) && is_in(area.y, area.height, y)
}

/// A press of the right button in a window of X11, in its pixels.
#[derive(Debug, PartialEq)]
struct RightPress {
    window: u32,
    x: f64,
    y: f64,
}

/// Called with every message of X11 that Chromium is about to handle.
pub(crate) fn look_at(message: &[u8]) {
    if let Some(press) = right_press(message)
        && let Some(window) = find(|native| native.window_handle() == c_ulong::from(press.window))
    {
        let display = window.native().and_then(|native| native.display());
        let scale = display.map_or(1.0, |display| f64::from(display.device_scale_factor()));
        let (x, y) = (press.x / scale, press.y / scale);
        if window.title_bar.contains(x, y) {
            report(window.id, Point { x, y });
        }
    }
}

/// `message` is as long as X11 says. libxcb puts a number of its own behind the first 32 bytes.
fn right_press(message: &[u8]) -> Option<RightPress> {
    let message = message.first_chunk::<PRESS_BYTES>()?;
    let two = |at: usize| Some(u16::from_ne_bytes(*message.get(at..)?.first_chunk()?));
    let four = |at: usize| Some(u32::from_ne_bytes(*message.get(at..)?.first_chunk()?));
    // With 16 bits behind the point.
    let position = |at: usize| Some(f64::from(four(at)?.cast_signed()) / 65536.0);
    let [device, source] = [two(10)?, two(56)?];
    // The same press also comes from the mouse itself, whose buttons can have other numbers.
    let is_from_pointer = device != source;
    let is_press = message[0] & !SENT == OF_EXTENSION && two(8)? == PRESS && four(16)? == RIGHT;
    (is_press && is_from_pointer).then_some(RightPress {
        window: four(24)?,
        x: position(44)?,
        y: position(48)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(button: u32, device: u16) -> Vec<u8> {
        let mut message = vec![0; 84];
        message[0] = OF_EXTENSION;
        message[8..10].copy_from_slice(&PRESS.to_ne_bytes());
        message[10..12].copy_from_slice(&device.to_ne_bytes());
        message[16..20].copy_from_slice(&button.to_ne_bytes());
        message[24..28].copy_from_slice(&77_u32.to_ne_bytes());
        message[44..48].copy_from_slice(&(300 << 16 | 0x8000_u32).to_ne_bytes());
        message[48..52].copy_from_slice(&(20_u32 << 16).to_ne_bytes());
        message[56..58].copy_from_slice(&9_u16.to_ne_bytes());
        message
    }

    #[test]
    fn only_the_right_button_of_the_pointer_counts() {
        let expected = RightPress {
            window: 77,
            x: 300.5,
            y: 20.0,
        };
        assert_eq!(right_press(&message(RIGHT, 2)), Some(expected));
        assert_eq!(right_press(&message(1, 2)), None);
        assert_eq!(right_press(&message(RIGHT, 9)), None);
        assert_eq!(right_press(&message(RIGHT, 2)[..32]), None);
    }

    #[test]
    fn buttons_in_the_bar_do_not_move_the_window() {
        let region = |x, width, draggable| DraggableRegion {
            bounds: Rect {
                x,
                y: 0,
                width,
                height: 40,
            },
            draggable,
        };
        let regions = Regions::default();
        regions.keep(&[region(0, 800, 1), region(0, 200, 0)]);
        assert!(regions.contains(500.0, 20.0));
        assert!(!regions.contains(100.0, 20.0));
        assert!(!regions.contains(500.0, 60.0));
    }
}
