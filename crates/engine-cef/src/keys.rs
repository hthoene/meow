//! Translates key events of CEF, which use the key codes of Windows on every system.

use cef::{KeyEvent, KeyEventType, sys::cef_event_flags_t};
use meow_core::{Key, KeyPress};

const COMMAND: cef_event_flags_t = if cfg!(target_os = "macos") {
    cef_event_flags_t::EVENTFLAG_COMMAND_DOWN
} else {
    cef_event_flags_t::EVENTFLAG_CONTROL_DOWN
};

/// A key with its modifiers, by the key code of Windows.
#[expect(clippy::struct_excessive_bools, reason = "each modifier is a key")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Combination {
    pub(crate) code: i32,
    /// Ctrl, or Command on macOS.
    pub(crate) command: bool,
    /// Only on macOS.
    pub(crate) control: bool,
    pub(crate) shift: bool,
    pub(crate) alt: bool,
}

impl Combination {
    pub(crate) fn pressed(event: &KeyEvent) -> Option<Self> {
        if event.type_ != KeyEventType::RAWKEYDOWN {
            return None;
        }
        Some(Self {
            code: event.windows_key_code,
            command: has(event, COMMAND),
            control: cfg!(target_os = "macos")
                && has(event, cef_event_flags_t::EVENTFLAG_CONTROL_DOWN),
            shift: has(event, cef_event_flags_t::EVENTFLAG_SHIFT_DOWN),
            alt: has(event, cef_event_flags_t::EVENTFLAG_ALT_DOWN)
                || has(event, cef_event_flags_t::EVENTFLAG_ALTGR_DOWN),
        })
    }
}

fn has(event: &KeyEvent, flag: cef_event_flags_t) -> bool {
    event.modifiers & flag_bits(flag) != 0
}

/// The key and its modifiers, if the event is the press of a key that shortcuts can use.
pub(crate) fn pressed(event: &KeyEvent) -> Option<KeyPress> {
    let pressed = Combination::pressed(event)?;
    Some(KeyPress {
        key: key(pressed.code)?,
        command: pressed.command,
        control: pressed.control,
        shift: pressed.shift,
        alt: pressed.alt,
        alt_graph: has(event, cef_event_flags_t::EVENTFLAG_ALTGR_DOWN),
    })
}

pub(crate) fn is_escape(event: &KeyEvent) -> bool {
    event.type_ == KeyEventType::RAWKEYDOWN && event.windows_key_code == 0x1B
}

/// Whether Shift is held, if the event is the press of Enter.
pub(crate) fn enter(event: &KeyEvent) -> Option<bool> {
    let is_enter = event.type_ == KeyEventType::RAWKEYDOWN && event.windows_key_code == 0x0D;
    is_enter.then(|| has(event, cef_event_flags_t::EVENTFLAG_SHIFT_DOWN))
}

/// The bindings use a signed type on Windows and an unsigned one elsewhere.
#[cfg_attr(
    not(target_os = "windows"),
    expect(clippy::useless_conversion, reason = "needed on Windows")
)]
fn flag_bits(flag: cef_event_flags_t) -> u32 {
    u32::try_from(flag.0).unwrap_or_default()
}

/// Keys that only modules use. Those for characters are where an American keyboard has them.
const OTHERS: [(i32, &str); 16] = [
    (0x08, "Backspace"),
    (0x0D, "Enter"),
    (0x1B, "Escape"),
    (0x20, "Space"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x26, "Up"),
    (0x28, "Down"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x6B, "Plus"),
    (0xBB, "Plus"),
    (0xBC, "Comma"),
    (0xBD, "Minus"),
    (0xBE, "Period"),
    (0xBF, "Slash"),
];

fn key(code: i32) -> Option<Key> {
    Some(match code {
        0x09 => Key::Tab,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        0x25 => Key::Left,
        0x27 => Key::Right,
        0x30..=0x39 | 0x41..=0x5A => Key::Character(char::from(u8::try_from(code).ok()?)),
        0x70..=0x87 => return Key::function(usize::try_from(code - 0x6F).ok()?),
        _ => {
            let (_, name) = OTHERS.iter().find(|(known, _)| *known == code)?;
            Key::Other(name)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_become_keys() {
        assert_eq!(key(0x54), Some(Key::Character('T')));
        assert_eq!(key(0x31), Some(Key::Character('1')));
        assert_eq!(key(0x74), Some(Key::F5));
        assert_eq!(key(0x78), Key::from_name("F9"));
        assert_eq!(key(0x0D), Key::from_name("Enter"));
        assert_eq!(key(0x10), None);
    }
}
